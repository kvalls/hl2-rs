//! Dynamic shadows of studio-model entities on the world, as Options > Video > Advanced > Shadow
//! detail sets them (`r_shadowrendertotexture`; Source SDK `game/client/clientshadowmgr.cpp`):
//! at Low every caster gets a blob, the installed `decals/simpleshadow` projected straight down
//! ([`Frame::blob`]); at Medium and High each caster's shadow is projected along the map's shadow
//! direction ([`Frame::render_to_texture`]) from its silhouette. Each frame the shadows in view are
//! ranked by screen area; the 32 largest get a fragment of the shadow page as big as their area
//! asks (`CTextureAllocator`) and their silhouette is drawn there when they moved, animate or got a
//! new fragment; the rest show the blob picture on the same projection (`DrawRenderToTextureShadowLOD`).
//! The geometry is [`hl2_simulation::shadows`]: the receivers are gathered on the map worker
//! ([`receivers`]); each caster keeps its receiver geometry, rebuilt when it moved a
//! quarter shadow texel, turned, changed sequence or changed look, drawn by [`ShadowMaterial`].
//!
//! Casters ([`caster`]): entities with a studio model and its rig, without `disableshadows`, drawn,
//! and with no caster up their parent chain; bounds as `C_BaseAnimating::GetRenderBounds`.
//! Silhouettes come from the model's coarsest level, posed; casters with pose parameters redraw
//! theirs every frame they are ranked. Only NPC shadows reach static props, and only at
//! render-to-texture detail.
mod caster;
mod draw;
mod gpu;
pub mod material;
#[cfg(test)]
mod owned_tests;
mod texture;
mod transition;

use crate::{
    FlyCamera,
    assets::{LoadedMap, MaterialData},
    gameplay::Gameplay,
    rendering::SourceEntity,
    simulation::Simulation,
    ui_host::Console,
    video::GameFrame,
    visibility::PvsDraw,
};
use bevy::{
    app::{App, Plugin, PostUpdate, Startup},
    asset::Assets,
    camera::Projection,
    ecs::{
        component::Component,
        query::With,
        resource::Resource,
        schedule::IntoScheduleConfigs,
        system::{Commands, Query, Res, ResMut},
    },
    image::Image,
    math::Vec2,
    mesh::Mesh,
    pbr::MaterialPlugin,
    render::storage::ShaderBuffer,
    time::Time,
    transform::{TransformSystems, components::Transform},
};
use caster::{Caster, Look};
use draw::Draws;
use hl2_simulation::shadows::{
    ShadowControl, TEXELS_PER_UNIT,
    allocator::uv_rect,
    linear_color,
    receivers::{Cast, Receivers, Scratch},
};
use hl2_ui::config::ShadowDetail;
pub use material::ShadowMaterial;
use modkit_core::World;
use std::{collections::BTreeMap, sync::Arc};
use texture::Textures;

/// The blob shadows' material.
pub const BLOB_MATERIAL: &str = "decals/simpleshadow";
/// Shadow geometry sits this far off its receivers (units): above impact decals (0.06), which it
/// darkens as the engine's shadow pass does.
const LIFT: f32 = 0.1;
/// A shadow is rebuilt once its caster moved a quarter of a shadow texel...
const MOVE: f32 = 0.25 / TEXELS_PER_UNIT;
/// ...or turned this far (radians; a quarter texel at 64 units from the origin).
const TURN: f32 = MOVE / 64.;
/// Silhouettes drawn per frame, largest on screen first (`r_shadowmaxrendered`).
const MAX_RENDERED: usize = 32;
const LOD_FADE_SECONDS: f32 = 0.8;

/// The receivers among the world's surfaces: not translucent, alpha-tested, additive or flagged
/// `SURF_NOSHADOWS` (the engine's surface flags for these keep shadows off them).
pub fn receivers(world: &World, materials: &BTreeMap<String, MaterialData>) -> Receivers {
    Receivers::new(&world.surfaces, |name| {
        !world
            .no_shadow_materials
            .contains(modkit_core::look::base(name))
            && materials.get(name).is_none_or(|m| {
                !(m.translucent || m.additive || m.opacity < 1. || m.alpha_cutoff.is_some())
            })
    })
}

/// The shadow material and the per-frame update, after entities are posed.
pub struct ShadowPlugin;

impl Plugin for ShadowPlugin {
    fn build(&self, app: &mut App) {
        gpu::install(app);
        app.add_plugins(MaterialPlugin::<ShadowMaterial>::default())
            .add_systems(Startup, draw::install_shadow_buffer)
            .add_systems(
                PostUpdate,
                update
                    .after(crate::rendering::present_entities)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// A caster's shadow draw.
#[derive(Component)]
pub struct ShadowDraw;

/// How shadows are drawn at the current detail.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Off,
    Blob,
    Texture,
}

/// The map's shadows: its receivers and settings, each caster's state and the textures.
#[derive(Resource)]
pub struct MapShadows {
    receivers: Arc<Receivers>,
    control: ShadowControl,
    textures: Textures,
    casters: Vec<Caster>,
    /// Model instances already looked at (runtime spawns append to the list).
    seen: usize,
    scratch: Scratch,
    /// Casters in view, largest first (kept between frames for its buffer).
    order: Vec<usize>,
    /// Entities with a draw the view's PVS kept last frame, by entity index (`0` = none/fail open, `1` = all culled, `2` = visible).
    potentially_visible: Vec<u8>,
    detail: Option<ShadowDetail>,
    batches: draw::ShadowBatches,
    /// Decals rebuilt and silhouettes drawn since the map was installed.
    rebuilds: u64,
    silhouettes: u64,
    lod_transitions: u64,
}

impl MapShadows {
    /// New receivers after the map's surfaces changed live; every shadow is laid again on
    /// them next frame.
    pub(crate) fn surfaces_changed(
        &mut self,
        world: &World,
        materials: &BTreeMap<String, MaterialData>,
    ) {
        self.receivers = Arc::new(receivers(world, materials));
        self.casters.iter_mut().for_each(Caster::invalidate);
    }
    /// Every shadow falls the way of `control` from the next frame on.
    pub(crate) fn turn(&mut self, control: ShadowControl) {
        self.control = control;
        self.casters.iter_mut().for_each(Caster::invalidate);
    }
    pub fn new(loaded: &LoadedMap) -> Self {
        let control = ShadowControl::from_world(&loaded.world);
        Self {
            receivers: loaded.shadow_receivers.clone(),
            textures: Textures::new(loaded, linear_color(control.color)),
            control,
            casters: Vec::new(),
            seen: 0,
            scratch: Scratch::default(),
            order: Vec::new(),
            potentially_visible: Vec::new(),
            detail: None,
            batches: draw::ShadowBatches::default(),
            rebuilds: 0,
            silhouettes: 0,
            lod_transitions: 0,
        }
    }

    /// Receivers, casters, shadows with geometry and their triangles, page fragments, work done.
    pub fn report(&self) -> serde_json::Value {
        let built = self.casters.iter().filter(|c| !c.decal.is_empty());
        let cells = self
            .casters
            .iter()
            .filter(|c| matches!(c.look, Some(Look::Cell(..))));
        serde_json::json!({
            "detail": self.detail.map(|d| format!("{d:?}")),
            "receiver_triangles": self.receivers.len(),
            "casters": self.casters.len(),
            "with_geometry": built.clone().count(),
            "decal_triangles": built.map(|c| c.decal.indices.len() / 3).sum::<usize>(),
            "in_view": self.order.len(),
            "textured": cells.count(),
            "rebuilds": self.rebuilds,
            "lod_transitions": self.lod_transitions,
            "silhouettes": self.silhouettes,
            "gpu_cells_submitted": self.textures.submitted.as_ref().map(|count|
                count.load(std::sync::atomic::Ordering::Relaxed)),
            "control": {"direction": self.control.direction.to_array(), "color": self.control.color,
                "distance": self.control.distance, "disabled": self.control.disabled},
        })
    }

    /// Adds a caster for every model instance new since the last call.
    fn find_casters(&mut self, world: &World) {
        for instance in &world.model_instances[self.seen.min(world.model_instances.len())..] {
            if let Some(id) = instance.entity
                && let Some(caster) = Caster::of(world, id, (instance.asset_key(), instance.scale))
            {
                self.casters.push(caster);
            }
        }
        self.seen = world.model_instances.len();
    }
}

type ShadowAssets<'w> = (
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<ShadowMaterial>>,
    ResMut<'w, Assets<Image>>,
    ResMut<'w, Assets<ShaderBuffer>>,
);
type CameraView<'w, 's> = (
    Query<'w, 's, (&'static Transform, &'static Projection), With<FlyCamera>>,
    Option<Res<'w, GameFrame>>,
);
type EntityDraws<'w, 's> = Query<'w, 's, (&'static SourceEntity, &'static PvsDraw)>;
/// Profiling, the frame budget and whether silhouettes go to the GPU pass.
type FrameOptions<'w> = (
    Option<Res<'w, crate::performance::Performance>>,
    Option<Res<'w, crate::video::GameFrame>>,
    Option<Res<'w, gpu::GpuSilhouettes>>,
    Res<'w, Time>,
);

/// The world camera, for screen areas: origin and forward in Source axes, and pixels per unit of
/// size at unit depth (viewport height over the tangent of half the vertical field of view).
struct View {
    origin: glam::Vec3,
    forward: glam::Vec3,
    right: glam::Vec3,
    up: glam::Vec3,
    /// Tangents of half the field of view, horizontal and vertical.
    tan: glam::Vec2,
    pixels: f32,
}

impl View {
    fn of((camera, frame): &CameraView) -> Option<Self> {
        let (transform, Projection::Perspective(p)) = camera.single().ok()? else {
            return None;
        };
        let source =
            |v: bevy::math::Vec3| glam::Vec3::from_array(crate::bevy_to_source(v).to_array());
        let size = frame.as_ref().map_or(glam::Vec2::new(1024., 768.), |f| {
            glam::Vec2::new(f.resolution.x as f32, f.resolution.y as f32)
        });
        let tan = (p.fov / 2.).tan();
        Some(Self {
            origin: source(transform.translation),
            forward: source(transform.forward().as_vec3()),
            right: source(transform.right().as_vec3()),
            up: source(transform.up().as_vec3()),
            tan: glam::Vec2::new(tan * size.x / size.y.max(1.), tan),
            pixels: size.y / tan,
        })
    }

    /// Whether a sphere touches the view frustum (`CullBox` on the shadow's box, made a sphere).
    fn sees(&self, (centre, radius): (glam::Vec3, f32)) -> bool {
        let to = centre - self.origin;
        let (x, y, z) = (to.dot(self.right), to.dot(self.up), to.dot(self.forward));
        let side =
            |offset: f32, tan: f32| offset.abs() - z * tan <= radius * (1. + tan * tan).sqrt();
        z > -radius && side(x, self.tan.x) && side(y, self.tan.y)
    }

    /// `ComputeScreenArea`: the squared pixel diameter of a sphere.
    fn area(&self, (centre, radius): (glam::Vec3, f32)) -> f32 {
        let depth = (centre - self.origin).dot(self.forward).max(1.);
        (radius * self.pixels / depth).powi(2)
    }
}

/// Each caster's shadow follows it: placed where it moved, textured by rank, hidden while it is.
pub(crate) fn update(
    mut commands: Commands,
    (ui, game, sim, blend): (
        Option<Res<Console>>,
        Res<Gameplay>,
        Res<Simulation>,
        crate::tick_blend::Blend<'_>,
    ),
    (shadows, mut actor_poses): (
        Option<ResMut<MapShadows>>,
        Option<ResMut<crate::rendering::actor_poses::ActorPoses>>,
    ),
    (mut meshes, mut materials, mut images, mut buffers): ShadowAssets,
    mut draws: Draws,
    (camera, entity_draws): (CameraView, EntityDraws),
    (performance, frame, gpu, time): FrameOptions,
) {
    let Some(mut shadows) = shadows else {
        return;
    };
    if gpu.is_some() {
        shadows.textures.use_gpu();
    }
    let _timing = crate::performance::scope(performance.as_deref(), "shadows");
    let detail = ui.map(|ui| ui.source.config.video.advanced.shadow_detail);
    if detail != shadows.detail {
        shadows.detail = detail;
        shadows.casters.iter_mut().for_each(Caster::invalidate);
    }
    shadows.find_casters(&game.world);
    shadows.textures.prepare(&mut materials, &mut images);
    let mode = match detail {
        _ if frame.is_some_and(|f| f.budget.no_shadows) => Mode::Off,
        Some(ShadowDetail::Low) => Mode::Blob,
        Some(_) if !shadows.control.disabled => Mode::Texture,
        _ => Mode::Off,
    };
    let view = View::of(&camera).filter(|_| mode == Mode::Texture);
    let shadows = &mut *shadows;
    if mode != Mode::Off {
        let count = game.world.entities.len();
        potentially_visible(&mut shadows.potentially_visible, &entity_draws, count);
    }
    let shown = place(
        &mut shadows.casters,
        (&game, &sim, blend.as_deref()),
        (&shadows.control, mode, view.as_ref()),
        &shadows.potentially_visible,
    );
    if mode == Mode::Texture {
        shadows.textures.page.advance_frame();
        let drawn = (&*game, blend.as_deref());
        shadows.silhouettes += rank(shadows, drawn, &mut images, actor_poses.as_deref_mut());
    }
    let mut any_changed = !shadows.batches.is_synced();
    let step = (time.delta_secs() / LOD_FADE_SECONDS).clamp(0., 1.);
    for (caster, is_shown) in shadows.casters.iter_mut().zip(shown) {
        let was_blending = caster.transition.blending();
        if is_shown && transition::update(caster, step, mode == Mode::Texture) {
            any_changed = true;
        }
        let started = !was_blending && caster.transition.blending();
        shadows.lod_transitions += u64::from(started);
        any_changed |= caster.shown != is_shown;
        caster.shown = is_shown;
        if !is_shown {
            continue;
        }
        let project = caster.look != Some(caster.wanted) || caster.moved;
        if caster.transition.blending() && (caster.moved || started) {
            lay(caster, (&shadows.receivers, &mut shadows.scratch), true);
        }
        if project {
            lay(caster, (&shadows.receivers, &mut shadows.scratch), false);
            shadows.rebuilds += 1;
            caster.look = Some(caster.wanted);
            caster.moved = false;
            any_changed = true;
        }
        (caster.use_atlas, caster.rect) = match caster.wanted {
            Look::Cell(corner, n) => (true, to_bevy(uv_rect((corner, n)))),
            Look::Blob | Look::Lod => (false, (Vec2::ZERO, Vec2::ONE)),
        };
    }
    if any_changed {
        shadows.batches.sync(
            &shadows.casters,
            (
                shadows.textures.atlas_material.clone(),
                shadows.textures.blob.clone(),
            ),
            (&mut commands, &mut meshes, &mut buffers),
            &mut draws,
        );
    }
    shadows.textures.refresh(&mut materials);
}

/// Marks entities by draw PVS visibility (`0` = no `PvsDraw`/fail open, `1` = all culled, `2` = visible).
fn potentially_visible(marks: &mut Vec<u8>, draws: &EntityDraws, count: usize) {
    marks.clear();
    marks.resize(count, 0);
    for (owner, pvs) in draws {
        if let Some(mark) = marks.get_mut(owner.0) {
            *mark = if !pvs.culled {
                2
            } else if *mark == 0 {
                1
            } else {
                *mark
            };
        }
    }
}

fn to_bevy((origin, size): (glam::Vec2, glam::Vec2)) -> (Vec2, Vec2) {
    (
        Vec2::from_array(origin.to_array()),
        Vec2::from_array(size.to_array()),
    )
}

/// Places every caster's frame; which are shown this frame. Shown casters in view get their
/// screen area; each keeps its look unless the mode changes it.
fn place(
    casters: &mut [Caster],
    (game, sim, blend): (
        &Gameplay,
        &Simulation,
        Option<&crate::tick_blend::TickBlend>,
    ),
    (control, mode, view): (&ShadowControl, Mode, Option<&View>),
    pvs: &[u8],
) -> Vec<bool> {
    let mut shown = vec![false; casters.len()];
    for index in 0..casters.len() {
        let id = casters[index].id;
        let hidden = mode == Mode::Off
            || !casters[index].casts(&game.scene)
            || pvs.get(id).copied().unwrap_or(0) == 1
            || crate::rendering::draw_hidden(game, id, None)
            || game.scene.render_fx.faded_out(id)
            || caster::under_caster(game, casters, id);
        let caster = &mut casters[index];
        caster.area = None;
        caster.retained = false;
        if hidden {
            continue;
        }
        let Some(moved) = caster.place((game, sim, blend), control, mode == Mode::Blob) else {
            continue;
        };
        caster.moved = moved;
        shown[index] = true;
        caster.wanted = match (mode, caster.look) {
            (Mode::Blob, _) => Look::Blob,
            _ => Look::Lod,
        };
        // The shadow reaches its cast distance past the caster: the sphere stretched along it.
        let reach = |(centre, radius): (glam::Vec3, f32)| {
            (
                centre + control.direction * (control.distance * 0.5),
                radius + control.distance * 0.5,
            )
        };
        if let (Some(view), Some(sphere)) = (view, caster.sphere())
            && view.sees(reach(sphere))
        {
            caster.area = Some(view.area(sphere));
        }
    }
    shown
}

fn pin_outgoing_cells(casters: &mut [Caster], order: &[usize], textures: &mut Textures) {
    for &index in order.iter().skip(MAX_RENDERED) {
        let caster = &mut casters[index];
        if caster.transition.weight > 0.
            && let (Some(id), Some(Look::Cell(at, size))) = (caster.texture, caster.look)
            && textures.page.rect(id) == Some((at, size))
        {
            caster.retained = textures.page.retain(id);
        }
    }
}

/// Ranks the casters in view by screen area: the first [`MAX_RENDERED`] get page fragments, their
/// silhouettes drawn when new, moved or animating; the rest take the blob look. Returns how many
/// silhouettes were drawn.
fn rank(
    shadows: &mut MapShadows,
    (game, blend): (&Gameplay, Option<&crate::tick_blend::TickBlend>),
    images: &mut Assets<Image>,
    mut actor_poses: Option<&mut crate::rendering::actor_poses::ActorPoses>,
) -> u64 {
    let MapShadows {
        casters,
        order,
        textures,
        ..
    } = shadows;
    order.clear();
    order.extend((0..casters.len()).filter(|&i| casters[i].area.is_some()));
    order.sort_by(|&a, &b| {
        casters[b]
            .area
            .unwrap_or(0.)
            .total_cmp(&casters[a].area.unwrap_or(0.))
    });
    pin_outgoing_cells(casters, order, textures);
    let mut drawn = 0;
    for (place, &index) in order.iter().enumerate() {
        let caster = &mut casters[index];
        caster.wanted = Look::Lod;
        if place >= MAX_RENDERED {
            continue;
        }
        let size = caster.size;
        let id = *caster
            .texture
            .get_or_insert_with(|| textures.page.allocate(size));
        let key = caster.silhouette_key(game, blend);
        let needs_redraw = if caster.dynamic {
            key.is_none() || caster.last_silhouette != key
        } else {
            caster.dirty
        };
        let fresh = textures
            .page
            .use_texture(id, needs_redraw, caster.area.unwrap_or(0.));
        let Some((corner, n)) = textures.page.rect(id) else {
            continue;
        };
        if fresh || needs_redraw {
            caster.silhouette(
                (game, blend),
                (textures, images),
                (n, corner),
                actor_poses.as_deref_mut(),
            );
            caster.last_silhouette = key;
            caster.dirty = false;
            drawn += 1;
        }
        caster.wanted = Look::Cell(corner, n);
    }
    drawn
}

/// Lays the caster's decal for its wanted look: the blob and cell looks keep the frame's clip
/// planes, the render-to-texture blob drops them (`ClearExtraClipPlanes`).
fn lay(caster: &mut Caster, (receivers, scratch): (&Receivers, &mut Scratch), blend_blob: bool) {
    let decal = if blend_blob {
        &mut caster.transition.blob
    } else {
        &mut caster.decal
    };
    let Some(frame) = caster.frame.as_mut() else {
        decal.clear();
        return;
    };
    let clip = if blend_blob || caster.wanted == Look::Lod {
        std::mem::take(&mut frame.clip)
    } else {
        Vec::new()
    };
    let cast = Cast {
        static_props: caster.npc && caster.wanted != Look::Blob,
        bias: 0,
        lift: LIFT,
    };
    receivers.decal(frame, cast, scratch, decal);
    if !clip.is_empty() {
        frame.clip = clip;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use modkit_core::{
        Surface, Vertex,
        animation::{Bone, Clip, ClipLayer, Pose, PoseParameter, Rig},
    };

    #[test]
    fn potentially_visible_marks_culled_casters_and_dynamic_silhouette_caches_unchanged_pose() {
        let mut world = World::default();
        let mut rig = Rig::default();
        rig.bones.push(Bone {
            name: "root".into(),
            parent: None,
            bind: Pose {
                position: glam::Vec3::ZERO,
                rotation: glam::Quat::IDENTITY,
            },
            inverse_bind: glam::Mat4::IDENTITY,
        });
        let pose = Pose {
            position: glam::Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
        };
        rig.clips.insert(
            "idle".into(),
            Clip {
                events: Vec::new(),
                fps: 10.,
                looping: true,
                frames: vec![
                    vec![pose],
                    vec![Pose {
                        position: glam::Vec3::X,
                        rotation: glam::Quat::IDENTITY,
                    }],
                ],
                layer: ClipLayer::default(),
            },
        );
        rig.pose_parameters.push(PoseParameter {
            name: "move_yaw".into(),
            start: -180.,
            end: 180.,
            looping: 0.,
        });
        for _ in 0..3 {
            world.entities.push(modkit_core::Entity {
                properties: vec![("classname".into(), "npc_citizen".into())],
            });
        }
        world.rigs.insert("dyn.mdl#0".into(), rig);
        let vert = |position| Vertex {
            position,
            uv: glam::Vec2::ZERO,
            color: [255; 4],
            light_uv: glam::Vec2::ZERO,
            skin: None,
            normal: glam::Vec3::Z,
        };
        world.model_assets.insert(
            "dyn.mdl#0".into(),
            vec![Surface {
                background: false,
                material: "models/test".into(),
                vertices: vec![
                    vert(glam::Vec3::ZERO),
                    vert(glam::Vec3::X),
                    vert(glam::Vec3::Y),
                ],
                indices: vec![0, 1, 2],
                lightmap: None,
                flex_source: None,
            }],
        );
        let mut game = Gameplay::synthetic(world);
        game.scene.states[0].animation = "idle".into();
        game.scene.states[0].visible = true;
        let control = ShadowControl::from_world(&game.world);
        let sim = Simulation::new(&game.world, glam::Vec3::ZERO, 0., 0., false, vec![]);
        let mut caster = Caster::of(&game.world, 0, ("dyn.mdl#0".into(), 1.)).unwrap();
        assert!(caster.dynamic);
        caster.place((&game, &sim, None), &control, false);
        caster.area = Some(256.);

        let mut app = App::new();
        app.insert_resource(game);
        let pvs = |culled| {
            let mut draw = PvsDraw::default();
            draw.culled = culled;
            draw
        };
        app.world_mut().spawn((SourceEntity(0), pvs(true)));
        app.world_mut().spawn((SourceEntity(1), pvs(true)));
        app.world_mut().spawn((SourceEntity(1), pvs(false)));
        let marks = app
            .world_mut()
            .run_system_once(|draws: EntityDraws| {
                let mut m = Vec::new();
                potentially_visible(&mut m, &draws, 3);
                m
            })
            .unwrap();
        assert_eq!(marks, vec![1, 2, 0]);

        let game = app.world().resource::<Gameplay>();
        let mut shadows = MapShadows {
            receivers: Arc::new(Receivers::default()),
            control,
            textures: Textures::batch_only(),
            casters: vec![caster],
            seen: 1,
            scratch: Scratch::default(),
            order: Vec::new(),
            potentially_visible: Vec::new(),
            detail: Some(ShadowDetail::High),
            batches: draw::ShadowBatches::default(),
            rebuilds: 0,
            silhouettes: 0,
            lod_transitions: 0,
        };
        let mut images = Assets::<Image>::default();
        assert_eq!(rank(&mut shadows, (game, None), &mut images, None), 1);
        shadows.textures.page.advance_frame();
        // Unchanged pose + rotation skips redundant silhouette redraw.
        assert_eq!(rank(&mut shadows, (game, None), &mut images, None), 0);
        // Advancing animation time invalidates the pose key and redraws once.
        shadows.textures.page.advance_frame();
        let game = app.world_mut().resource_mut::<Gameplay>().into_inner();
        game.scene.time += 0.2;
        let game = app.world().resource::<Gameplay>();
        assert_eq!(rank(&mut shadows, (game, None), &mut images, None), 1);

        // One at rest is laid again when the ground or the way shadows fall changes, once.
        let control = |shadows: &MapShadows| ShadowControl {
            direction: shadows.control.direction,
            ..ShadowControl::from_world(&game.world)
        };
        let lies = |shadows: &mut MapShadows| {
            let control = control(shadows);
            let drawn = (game, &sim, None);
            shadows.casters[0].place(drawn, &control, false).unwrap()
        };
        assert!(!lies(&mut shadows));
        shadows.surfaces_changed(&game.world, &BTreeMap::new());
        assert!(lies(&mut shadows) && !lies(&mut shadows));
        let direction = glam::Vec3::new(0.6, 0., -0.8);
        shadows.turn(ShadowControl {
            direction,
            ..control(&shadows)
        });
        assert!(lies(&mut shadows) && !lies(&mut shadows));
        assert_eq!(shadows.control.direction, direction);
    }
}

//! Conservative Source PVS rejection, after current animated bounds and transforms.
use crate::rendering::water::mirror::WORLD_LAYER;
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{RenderLayers, VisibilitySystems, VisibleEntities},
    },
    prelude::*,
};
use source_assets::visibility::VisibilityIndex;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The clusters that can be seen from one.
type Row = Arc<BTreeSet<i16>>;
/// More different places than this at once are not told apart.
const MOST_EYES: usize = 32;

#[derive(Component, Default)]
pub struct PvsDraw {
    pub culled: bool,
    /// Which of the frame's eyes see it, a bit for each.
    seen: u32,
    tested: Option<(u64, glam::Vec3, glam::Vec3, u32)>,
}
/// Where a camera sees from that is not where it is: a mirrored eye is under the ground.
#[derive(Component)]
pub struct PvsEye(pub Vec3);
#[derive(Resource)]
pub struct SourceVisibility {
    index: Option<VisibilityIndex>,
    rows: BTreeMap<i16, Option<Row>>,
    error: Option<String>,
    checked: usize,
    culled: usize,
    /// Draws that a camera left to another one's eye.
    kept_apart: usize,
    clusters: Vec<i16>,
    /// The cameras of this frame, and the bit of the place each one sees from.
    eyes: Vec<(Entity, u32)>,
    disabled: bool,
    view_epoch: u64,
    unrestricted: bool,
    reused: usize,
}
impl SourceVisibility {
    pub fn new(index: anyhow::Result<VisibilityIndex>, disabled: bool) -> Self {
        let (index, error) = match index {
            Ok(index) => (Some(index), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        };
        Self {
            index,
            rows: BTreeMap::new(),
            error,
            checked: 0,
            culled: 0,
            kept_apart: 0,
            clusters: vec![],
            eyes: vec![],
            disabled,
            view_epoch: 0,
            unrestricted: true,
            reused: 0,
        }
    }
    fn row(&mut self, eye: glam::Vec3) -> anyhow::Result<Option<Row>> {
        let Some(index) = &self.index else {
            return Ok(None);
        };
        let cluster = index.cluster(eye)?;
        self.clusters.push(cluster);
        if let Some(row) = self.rows.get(&cluster) {
            return Ok(row.clone());
        }
        let row = index.row(cluster)?.map(Arc::new);
        if self.rows.len() >= 8 {
            self.rows.clear();
        }
        self.rows.insert(cluster, row.clone());
        Ok(row)
    }
    /// What can be seen from each place that an active camera looks at the world from; `None`:
    /// everything.
    fn look(&mut self, cameras: &Query<ViewItem>) -> Option<Vec<Row>> {
        self.eyes.clear();
        if self.disabled || self.index.is_none() {
            return None;
        }
        self.error = None;
        let world_layers = RenderLayers::from_layers(&[0, 5, WORLD_LAYER]);
        let (mut rows, mut everything) = (Vec::<Row>::new(), false);
        for (camera, view, transform, layers, eye) in cameras {
            let layers = layers.unwrap_or_default();
            if !view.is_active || !layers.intersects(&world_layers) {
                continue;
            }
            let eye = eye.map_or(transform.translation(), |eye| eye.0);
            match self.row(source(eye)) {
                Ok(Some(row)) => {
                    let known = rows.iter().position(|known| Arc::ptr_eq(known, &row));
                    let at = known.unwrap_or(rows.len());
                    if known.is_none() {
                        rows.push(row);
                    }
                    self.eyes.push((camera, 1 << (at % MOST_EYES)));
                }
                Ok(None) => everything = true,
                Err(error) => {
                    self.error = Some(format!("{error:#}"));
                    everything = true;
                }
            }
        }
        (!everything && !rows.is_empty() && rows.len() <= MOST_EYES).then_some(rows)
    }
    /// The rows that reach a draw, a bit for each; all of them when the tree cannot say.
    fn seen(&mut self, draw: &mut PvsDraw, bounds: (glam::Vec3, glam::Vec3), rows: &[Row]) -> u32 {
        let (center, extent) = bounds;
        if let Some((epoch, old_center, old_extent, seen)) = draw.tested
            && (epoch, old_center, old_extent) == (self.view_epoch, center, extent)
        {
            self.reused += 1;
            return seen;
        }
        let index = (self.index.as_ref()).expect("restricted views have an index");
        // Keep coplanar surfaces and compensate float basis/bounds rounding.
        let extent_padded = extent + glam::Vec3::splat(1. / 32.);
        let (low, high) = (center - extent_padded, center + extent_padded);
        let mut seen = 0;
        for (at, row) in rows.iter().enumerate() {
            match index.bounds_visible(low, high, row) {
                Ok(found) => seen |= u32::from(found) << at,
                Err(error) => {
                    self.error = Some(format!("{error:#}"));
                    draw.tested = None;
                    return u32::MAX;
                }
            }
        }
        draw.tested = Some((self.view_epoch, center, extent, seen));
        seen
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"enabled":!self.disabled,"index_available":self.index.is_some(),"view_clusters":self.clusters,"cached_rows":self.rows.len(),"checked_draws":self.checked,"culled_draws":self.culled,"draws_kept_apart":self.kept_apart,"reused_bounds_tests":self.reused,"error":self.error,"policy":"current animated bounds; every active world, mirror and monitor view draws what its own eye sees, fail open without valid PVS; sky/viewmodels excluded; area portals and occluders remain incomplete"})
    }
}
type DrawItem = (
    &'static mut PvsDraw,
    &'static mut Visibility,
    &'static GlobalTransform,
    &'static Aabb,
    Option<&'static crate::rendering::SourceEntity>,
    Option<&'static crate::rendering::NpcWeaponDraw>,
    Option<&'static crate::rendering::portal_windows::PortalWindowDraw>,
);
type ViewItem = (
    Entity,
    &'static Camera,
    &'static GlobalTransform,
    Option<&'static RenderLayers>,
    Option<&'static PvsEye>,
);
/// Whether the game itself hides a draw. A window draws its brush whether the brush is shown or not.
fn hidden(
    game: &crate::gameplay::Gameplay,
    owner: usize,
    weapon: Option<&crate::rendering::NpcWeaponDraw>,
    window: Option<&crate::rendering::portal_windows::PortalWindowDraw>,
) -> bool {
    match window {
        Some(window) => window.clear() || game.scene.states[owner].killed,
        None => crate::rendering::draw_hidden(game, owner, weapon),
    }
}
fn source(at: Vec3) -> glam::Vec3 {
    glam::Vec3::from_array(crate::bevy_to_source(at).to_array())
}
/// The middle and the half size of a draw's box, along Source's axes.
fn source_bounds(transform: &GlobalTransform, aabb: &Aabb) -> (glam::Vec3, glam::Vec3) {
    let affine = transform.affine();
    let center = affine.transform_point3a(aabb.center);
    let matrix = affine.matrix3;
    let extent = matrix.x_axis.abs() * aabb.half_extents.x
        + matrix.y_axis.abs() * aabb.half_extents.y
        + matrix.z_axis.abs() * aabb.half_extents.z;
    (source(center.into()), source(extent.into()).abs())
}
/// One pass before Bevy looks what each camera sees, and one after it.
pub fn add_systems(app: &mut App) {
    let before = present
        .after(VisibilitySystems::CalculateBounds)
        .before(VisibilitySystems::VisibilityPropagate);
    let after = keep_apart.after(VisibilitySystems::CheckVisibility);
    app.add_systems(PostUpdate, (before, after));
}

pub fn present(
    mut visibility: ResMut<SourceVisibility>,
    game: Res<crate::gameplay::Gameplay>,
    cameras: Query<ViewItem>,
    mut draws: Query<DrawItem>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    let _timing = crate::performance::scope(performance.as_deref(), "source_pvs");
    let visibility = &mut *visibility;
    (visibility.checked, visibility.culled, visibility.reused) = (0, 0, 0);
    let previous_clusters = std::mem::take(&mut visibility.clusters);
    let rows = visibility.look(&cameras);
    let unrestricted = rows.is_none();
    if visibility.clusters != previous_clusters || unrestricted != visibility.unrestricted {
        visibility.view_epoch = visibility.view_epoch.wrapping_add(1);
    }
    visibility.unrestricted = unrestricted;
    for (mut pvs, mut draw, transform, aabb, owner, weapon, window) in &mut draws {
        let scene_hidden = owner.is_some_and(|owner| hidden(&game, owner.0, weapon, window));
        visibility.checked += 1;
        let seen = match &rows {
            Some(rows) if !scene_hidden => {
                visibility.seen(&mut pvs, source_bounds(transform, aabb), rows)
            }
            _ => u32::MAX,
        };
        let culled = seen == 0;
        if pvs.culled != culled || pvs.seen != seen {
            (pvs.culled, pvs.seen) = (culled, seen);
        }
        visibility.culled += usize::from(culled);
        let desired = if scene_hidden || culled {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *draw != desired {
            *draw = desired;
        }
    }
}

/// After Bevy's own check, which knows one answer for all cameras: a camera leaves out what only
/// another one's eye sees, as every view of Source has a list of its own.
fn keep_apart(
    mut visibility: ResMut<SourceVisibility>,
    draws: Query<&PvsDraw>,
    mut cameras: Query<&mut VisibleEntities>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    let visibility = &mut *visibility;
    visibility.kept_apart = 0;
    let same = |pair: &[(Entity, u32)]| pair[0].1 == pair[1].1;
    if visibility.unrestricted || visibility.eyes.windows(2).all(same) {
        return;
    }
    let _timing = crate::performance::scope(performance.as_deref(), "source_pvs_views");
    for &(camera, eye) in &visibility.eyes {
        let Ok(mut visible) = cameras.get_mut(camera) else {
            continue;
        };
        for drawn in visible.entities.values_mut() {
            let before = drawn.len();
            drawn.retain(|&draw| draws.get(draw).map_or(true, |draw| draw.seen & eye != 0));
            visibility.kept_apart += before - drawn.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    fn tree(front: i16) -> VisibilityIndex {
        let mut lumps = vec![vec![]; 64];
        lumps[1] = vec![0; 20];
        lumps[1][..4].copy_from_slice(&1f32.to_le_bytes());
        lumps[5] = vec![0; 32];
        lumps[5][4..8].copy_from_slice(&(-1i32).to_le_bytes());
        lumps[5][8..12].copy_from_slice(&(-2i32).to_le_bytes());
        lumps[10] = vec![0; 64];
        lumps[10][4..6].copy_from_slice(&front.to_le_bytes());
        lumps[10][36..38].copy_from_slice(&1i16.to_le_bytes());
        lumps[14] = vec![0; 48];
        lumps[4] = vec![0; 22];
        lumps[4][..4].copy_from_slice(&2i32.to_le_bytes());
        lumps[4][4..8].copy_from_slice(&20i32.to_le_bytes());
        lumps[4][12..16].copy_from_slice(&21i32.to_le_bytes());
        lumps[4][20] = 1;
        lumps[4][21] = 2;
        VisibilityIndex::new(&lumps, 1).unwrap()
    }
    #[test]
    fn active_view_union_uses_current_bounds_preserves_script_visibility_and_fails_open() {
        let mut app = App::new();
        let game = crate::gameplay::Gameplay::synthetic(modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "prop_dynamic".into())],
            }],
            ..default()
        });
        app.insert_resource(game)
            .insert_resource(SourceVisibility::new(Ok(tree(0)), false));
        app.world_mut().spawn((
            Camera::default(),
            GlobalTransform::from_translation(Vec3::X * 100.),
            RenderLayers::layer(0),
        ));
        let monitor = app
            .world_mut()
            .spawn((
                Camera {
                    is_active: false,
                    ..default()
                },
                GlobalTransform::from_translation(-Vec3::X * 100.),
                RenderLayers::layer(0),
            ))
            .id();
        let front = app
            .world_mut()
            .spawn((
                PvsDraw::default(),
                Visibility::Inherited,
                GlobalTransform::from_translation(Vec3::X * 10.),
                Aabb {
                    center: default(),
                    half_extents: Vec3::ONE.into(),
                },
            ))
            .id();
        let back = app
            .world_mut()
            .spawn((
                PvsDraw::default(),
                Visibility::Inherited,
                GlobalTransform::from_translation(-Vec3::X * 10.),
                Aabb {
                    center: default(),
                    half_extents: Vec3::ONE.into(),
                },
            ))
            .id();
        let boundary = app
            .world_mut()
            .spawn((
                PvsDraw::default(),
                Visibility::Inherited,
                GlobalTransform::IDENTITY,
                Aabb {
                    center: default(),
                    half_extents: Vec3::new(0., 1., 1.).into(),
                },
            ))
            .id();
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(front).unwrap(),
            Visibility::Inherited
        );
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Hidden
        );
        assert_eq!(
            *app.world().get::<Visibility>(boundary).unwrap(),
            Visibility::Inherited
        );
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(app.world().resource::<SourceVisibility>().reused, 3);
        app.world_mut()
            .get_mut::<Camera>(monitor)
            .unwrap()
            .is_active = true;
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(app.world().resource::<SourceVisibility>().reused, 0);
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Inherited
        );
        app.world_mut()
            .entity_mut(front)
            .insert(crate::rendering::SourceEntity(0));
        app.world_mut()
            .resource_mut::<crate::gameplay::Gameplay>()
            .scene
            .states[0]
            .visible = false;
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(front).unwrap(),
            Visibility::Hidden
        );
        // A moved current bound is visible immediately, with no prior ViewVisibility dependency.
        app.world_mut()
            .get_mut::<Camera>(monitor)
            .unwrap()
            .is_active = false;
        *app.world_mut().get_mut::<GlobalTransform>(back).unwrap() =
            GlobalTransform::from_translation(Vec3::X * 10.);
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Inherited
        );
        *app.world_mut().get_mut::<GlobalTransform>(back).unwrap() =
            GlobalTransform::from_translation(-Vec3::X * 10.);
        app.world_mut().resource_mut::<SourceVisibility>().index = Some(tree(-1));
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Inherited
        );
        assert_eq!(
            *app.world().get::<Visibility>(front).unwrap(),
            Visibility::Hidden
        );
        assert!(!app.world().get::<PvsDraw>(back).unwrap().culled);
    }

    #[test]
    fn each_camera_draws_what_its_own_eye_sees() {
        let mut app = App::new();
        app.insert_resource(crate::gameplay::Gameplay::synthetic(default()))
            .insert_resource(SourceVisibility::new(Ok(tree(0)), false));
        let world = app.world_mut();
        let box_at = |x: f32| {
            (
                PvsDraw::default(),
                Visibility::Inherited,
                GlobalTransform::from_translation(Vec3::X * x),
                Aabb {
                    center: default(),
                    half_extents: Vec3::ONE.into(),
                },
            )
        };
        let (front, back) = (
            world.spawn(box_at(10.)).id(),
            world.spawn(box_at(-10.)).id(),
        );
        let other = world.spawn_empty().id();
        // Bevy found all of them in front of both cameras. One has its eye elsewhere.
        let class = std::any::TypeId::of::<Mesh3d>();
        let mut all = VisibleEntities::default();
        all.get_mut(class).extend([front, back, other]);
        let at = GlobalTransform::from_translation(Vec3::X * 100.);
        let main = world.spawn((Camera::default(), at, all.clone())).id();
        let mirror = (world.spawn((Camera::default(), at, all, PvsEye(Vec3::X * -100.)))).id();
        world.run_system_once(present).unwrap();
        world.run_system_once(keep_apart).unwrap();
        let drawn = |camera| {
            app.world()
                .get::<VisibleEntities>(camera)
                .unwrap()
                .get(class)
        };
        assert_eq!(drawn(main), [front, other]);
        assert_eq!(drawn(mirror), [back, other]);
        assert_eq!(app.world().resource::<SourceVisibility>().kept_apart, 2);
    }
}

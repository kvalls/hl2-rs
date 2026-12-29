//! Conservative Source PVS rejection, after current animated bounds and transforms.
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{RenderLayers, VisibilitySystems, VisibleEntities},
    },
    prelude::*,
};
use source_assets::visibility::{PvsRow, VisibilityIndex};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak},
};

/// More different places to see from than this at once are not told apart: all is drawn.
const MOST_EYES: usize = 32;
// Keep coplanar surfaces and compensate float basis/bounds rounding.
const PADDING: glam::Vec3 = glam::Vec3::splat(1. / 32.);

/// The last PVS test of one draw. `clusters` lists the leaf clusters its padded bounds touch,
/// filled on the first view change while the bounds stay put, so later view changes cost only
/// bitset lookups instead of a tree walk; it keeps its capacity when the bounds move.
#[derive(Default)]
struct Tested {
    epoch: u64,
    center: glam::Vec3,
    extent: glam::Vec3,
    /// Which of the frame's eyes see it, a bit for each.
    seen: u32,
    listed: bool,
    clusters: Vec<i16>,
}
/// A view whose PVS comes from this point (Source units) instead of its camera: a water
/// reflection uses the water's, as its mirrored eye often lies in solid.
#[derive(Component, Clone, Copy, Debug)]
pub struct PvsEye(pub glam::Vec3);
#[derive(Component, Default)]
pub struct PvsDraw {
    pub culled: bool,
    /// Which of the frame's eyes see it, a bit for each.
    seen: u32,
    tested: Option<Tested>,
}
#[derive(Resource)]
pub struct SourceVisibility {
    index: Option<VisibilityIndex>,
    rows: BTreeMap<i16, Option<Arc<PvsRow>>>,
    /// What is seen from each different place, and the cameras with the bit of theirs.
    views: Vec<Arc<PvsRow>>,
    eyes: Vec<(Entity, u32)>,
    /// Draws that a camera left to another one's eye.
    kept_apart: usize,
    stack: Vec<i32>,
    error: Option<String>,
    checked: usize,
    culled: usize,
    clusters: Vec<i16>,
    disabled: bool,
    view_epoch: u64,
    unrestricted: bool,
    reused: usize,
    listed: usize,
    /// A view beside the ones of the last frame draws in the next one.
    new_view: bool,
    /// Boxes a world extension opened in what the visibility data calls solid (Source units).
    open: Vec<modkit_core::OpenedRegion>,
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
            views: vec![],
            eyes: vec![],
            kept_apart: 0,
            stack: vec![],
            error,
            checked: 0,
            culled: 0,
            clusters: vec![],
            disabled,
            view_epoch: 0,
            unrestricted: true,
            reused: 0,
            listed: 0,
            new_view: false,
            open: Vec::new(),
        }
    }
    /// Draws touching one of `open` (extension-made space the visibility data does not know)
    /// are never culled. Retail maps pass none, so the test costs nothing there.
    pub fn with_open_regions(mut self, open: Vec<modkit_core::OpenedRegion>) -> Self {
        self.open = open;
        self
    }
    /// Starts a frame: clears its counters, follows the boxes live edits opened since, and
    /// returns the last frame's view clusters.
    fn begin(&mut self, opened: &[modkit_core::OpenedRegion]) -> Vec<i16> {
        if self.open != opened {
            self.open = opened.to_vec();
        }
        (self.checked, self.culled) = (0, 0);
        (self.reused, self.listed) = (0, 0);
        self.new_view = false;
        if self.index.is_some() {
            self.error = None;
        }
        std::mem::take(&mut self.clusters)
    }
    fn row(&mut self, eye: glam::Vec3) -> anyhow::Result<Option<Arc<PvsRow>>> {
        let Some(index) = &self.index else {
            return Ok(None);
        };
        let cluster = index.cluster(eye)?;
        self.clusters.push(cluster);
        self.cached_row(cluster)
    }

    fn cached_row(&mut self, cluster: i16) -> anyhow::Result<Option<Arc<PvsRow>>> {
        if let Some(row) = self.rows.get(&cluster) {
            return Ok(row.clone());
        }
        let Some(index) = &self.index else {
            return Ok(None);
        };
        let row = index.row(cluster)?.map(Arc::new);
        if self.rows.len() >= 8 {
            self.rows.clear();
        }
        self.rows.insert(cluster, row.clone());
        Ok(row)
    }

    fn eye_row(&mut self, eye: glam::Vec3) -> Option<Arc<PvsRow>> {
        let eye = modkit_core::OpenedRegion::leaf_point(&self.open, eye);
        let cluster = self.index.as_ref()?.cluster(eye).ok()?;
        self.cached_row(cluster).ok().flatten()
    }

    /// Brush depth is sampled before draw culling. Use the effect eye now, not a
    /// previous frame's result or the union with monitor and reflection cameras.
    pub(crate) fn brush_view(
        &mut self,
        eye: glam::Vec3,
        opened: &[modkit_core::OpenedRegion],
    ) -> Option<BrushView<'_>> {
        if self.disabled || !opened.is_empty() || !self.open.is_empty() {
            return None;
        }
        let row = self.eye_row(eye)?;
        Some(BrushView {
            row,
            visibility: self,
        })
    }

    /// Actor visibility shares the decoded rows and traversal scratch with draw culling.
    pub(crate) fn actor_rows(
        &mut self,
        eyes: impl IntoIterator<Item = glam::Vec3>,
    ) -> Option<Vec<Arc<PvsRow>>> {
        eyes.into_iter().map(|eye| self.eye_row(eye)).collect()
    }

    pub(crate) fn actor_visible(
        &mut self,
        rows: &[Arc<PvsRow>],
        low: glam::Vec3,
        high: glam::Vec3,
    ) -> bool {
        let (center, extent) = ((low + high) / 2., (high - low) / 2.);
        if touches(&self.open, (center, extent)) {
            return true;
        }
        self.index.as_ref().is_none_or(|index| {
            rows.iter().any(|row| {
                index
                    .bounds_visible(low, high, row, &mut self.stack)
                    .unwrap_or(true)
            })
        })
    }
    /// Announces a view for this frame from `eye` along `forward` (Source units): what the last
    /// frame culled may be seen now, so it is posed again. For an eye in solid, returns the
    /// first point ahead whose PVS the view can borrow; without one it sees everything.
    pub(crate) fn prepare_view(
        &mut self,
        eye: glam::Vec3,
        forward: glam::Vec3,
    ) -> Option<glam::Vec3> {
        const STEP: f32 = 16.;
        const STEPS: u16 = 256;
        self.new_view = true;
        let index = self.index.as_ref()?;
        let open = |at: &glam::Vec3| index.cluster(*at).is_ok_and(|c| c >= 0);
        if open(&eye) || self.open.iter().any(|r| r.overlaps(eye, eye)) {
            return None;
        }
        (1..=STEPS)
            .map(|n| eye + forward * (STEP * f32::from(n)))
            .find(open)
    }

    pub(crate) fn camera_cluster_stable(&self, eye: glam::Vec3) -> bool {
        !self.unrestricted
            && !self.disabled
            && !self.new_view
            && self.index.as_ref().is_some_and(|idx| {
                idx.cluster(eye)
                    .ok()
                    .is_some_and(|c| self.clusters.contains(&c))
            })
    }

    pub(crate) fn point_visible(&self, point: glam::Vec3) -> bool {
        self.unrestricted
            || self.disabled
            || self.views.is_empty()
            || self.index.as_ref().is_none_or(|idx| {
                idx.cluster(point)
                    .is_ok_and(|c| self.views.iter().any(|row| row.contains(c)))
            })
    }

    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"enabled":!self.disabled,"index_available":self.index.is_some(),"view_clusters":self.clusters,"cached_rows":self.rows.len(),"checked_draws":self.checked,"culled_draws":self.culled,"draws_kept_apart":self.kept_apart,"reused_bounds_tests":self.reused,"listed_bounds_tests":self.listed,"error":self.error,"policy":"current animated bounds; every active world, mirror and monitor view draws what its own eye sees, fail open without valid PVS; sky/viewmodels excluded; area portals and occluders remain incomplete"})
    }
}

/// A brush's local box at the pose drawn this frame, in Source units.
pub(crate) fn brush_bounds(
    b: &modkit_core::BrushModel,
    (origin, rotation): (glam::Vec3, glam::Quat),
) -> (glam::Vec3, glam::Vec3) {
    let center = origin + rotation * ((b.mins + b.maxs) * 0.5);
    let extent = (b.maxs - b.mins) * 0.5;
    let r = glam::Mat3::from_quat(rotation);
    let extent = r.x_axis.abs() * extent.x + r.y_axis.abs() * extent.y + r.z_axis.abs() * extent.z;
    (center - extent, center + extent)
}

pub(crate) struct BrushView<'a> {
    row: Arc<PvsRow>,
    visibility: &'a mut SourceVisibility,
}

/// One result per brush model. A weak identity lets evicted row data go.
#[derive(Clone, Default)]
pub(crate) struct BrushTest {
    row: Weak<PvsRow>,
    pose: (glam::Vec3, glam::Quat),
    bounds: (glam::Vec3, glam::Vec3),
    visible: bool,
}

impl BrushView<'_> {
    pub(crate) fn visible(
        &mut self,
        brush: &modkit_core::BrushModel,
        pose: (glam::Vec3, glam::Quat),
        last: &mut BrushTest,
    ) -> bool {
        let bounds = (brush.mins, brush.maxs);
        if std::ptr::eq(last.row.as_ptr(), Arc::as_ptr(&self.row))
            && last.pose == pose
            && last.bounds == bounds
        {
            return last.visible;
        }
        let (low, high) = brush_bounds(brush, pose);
        let visible = self.visibility.actor_visible(
            std::slice::from_ref(&self.row),
            low - PADDING,
            high + PADDING,
        );
        *last = BrushTest {
            row: Arc::downgrade(&self.row),
            pose,
            bounds,
            visible,
        };
        visible
    }
}

/// How a draw's PVS answer was found this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    /// Same bounds and views as last frame.
    Reused,
    /// Same bounds, new views: the cached cluster list against the new rows.
    Listed,
    /// New bounds: an early-exit tree walk.
    Walked,
}

/// Whether bounds `center ± extent` overlap one of `open`.
fn touches(open: &[modkit_core::OpenedRegion], (center, extent): (glam::Vec3, glam::Vec3)) -> bool {
    open.iter()
        .any(|r| r.overlaps(center - extent, center + extent))
}

/// Which view rows see a draw with bounds `center ± extent` (Source units), a bit for each.
fn test_draw(
    tested: &mut Option<Tested>,
    (center, extent): (glam::Vec3, glam::Vec3),
    (index, views, epoch): (&VisibilityIndex, &[Arc<PvsRow>], u64),
    stack: &mut Vec<i32>,
) -> anyhow::Result<(u32, Answer)> {
    let (mins, maxs) = (center - extent - PADDING, center + extent + PADDING);
    let same = tested
        .as_ref()
        .is_some_and(|t| t.center == center && t.extent == extent);
    let mut last = tested.take().unwrap_or_default();
    let answer = if same && last.epoch == epoch {
        Answer::Reused
    } else if same {
        if !last.listed {
            index.bounds_clusters(mins, maxs, stack, &mut last.clusters)?;
            last.listed = true;
        }
        last.seen = 0;
        for (at, row) in views.iter().enumerate() {
            let found = last.clusters.iter().any(|&c| row.contains(c));
            last.seen |= u32::from(found) << at;
        }
        Answer::Listed
    } else {
        last.seen = 0;
        for (at, row) in views.iter().enumerate() {
            last.seen |= u32::from(index.bounds_visible(mins, maxs, row, stack)?) << at;
        }
        last.listed = false;
        Answer::Walked
    };
    last.epoch = epoch;
    last.center = center;
    last.extent = extent;
    let seen = last.seen;
    *tested = Some(last);
    Ok((seen, answer))
}
type DrawItem = (
    &'static mut PvsDraw,
    &'static mut Visibility,
    &'static GlobalTransform,
    &'static Aabb,
    Option<&'static crate::rendering::SourceEntity>,
    Option<&'static crate::rendering::NpcWeaponDraw>,
    Has<crate::rendering::portal_windows::PortalWindowDraw>,
);
/// Whether the game itself hides a draw. A window draws its brush whether that is shown or not.
fn hidden(
    game: &crate::gameplay::Gameplay,
    owner: usize,
    weapon: Option<&crate::rendering::NpcWeaponDraw>,
    window: bool,
) -> bool {
    if window {
        return game.scene.states.get(owner).is_none_or(|s| s.killed);
    }
    crate::rendering::draw_hidden(game, owner, weapon)
}
type ViewItem = (
    Entity,
    &'static Camera,
    &'static GlobalTransform,
    Option<&'static RenderLayers>,
    Option<&'static PvsEye>,
);

/// Decides what is drawn after the bounds are known, and by which camera once Bevy has listed what
/// is in front of each.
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
    (performance, warmup): (
        Option<Res<crate::performance::Performance>>,
        Option<Res<crate::rendering::variant_warmup::VariantWarmup>>,
    ),
) {
    let _timing = crate::performance::scope(performance.as_deref(), "source_pvs");
    let previous_clusters = visibility.begin(&game.world.opened);
    let world_layers = RenderLayers::layer(0).with(5);
    let mut rows = std::mem::take(&mut visibility.views);
    rows.clear();
    visibility.eyes.clear();
    // The variant warm-up draws every map draw behind the loading cover (`warm_world_variants`).
    let mut unrestricted =
        visibility.disabled || visibility.index.is_none() || warmup.is_some_and(|w| w.active());
    if !unrestricted {
        for (view, camera, transform, layers, eye) in &cameras {
            let Some(at) = view_point(camera, transform, layers, eye, &world_layers) else {
                continue;
            };
            match visibility.row(at) {
                Ok(Some(row)) => {
                    let known = rows.iter().position(|known| Arc::ptr_eq(known, &row));
                    let at = known.unwrap_or(rows.len());
                    if known.is_none() {
                        rows.push(row);
                    }
                    visibility.eyes.push((view, 1 << (at % MOST_EYES)));
                }
                // A camera in solid (noclip) sees everything. A view that borrows a point's PVS
                // (the water reflection uses the water's leaf, SDK viewrender.cpp DrawSetup with
                // the visible fog volume leaf) adds nothing when that point misses every leaf.
                Ok(None) => unrestricted |= eye.is_none(),
                Err(error) => {
                    visibility.error = Some(format!("{error:#}"));
                    unrestricted = true;
                }
            }
        }
    }
    if rows.is_empty() || rows.len() > MOST_EYES {
        unrestricted = true;
    }
    if visibility.clusters != previous_clusters || unrestricted != visibility.unrestricted {
        visibility.view_epoch = visibility.view_epoch.wrapping_add(1);
    }
    visibility.unrestricted = unrestricted;
    let state = &mut *visibility;
    for (mut pvs, mut draw, transform, aabb, owner, weapon, window) in &mut draws {
        let scene_hidden = owner.is_some_and(|owner| hidden(&game, owner.0, weapon, window));
        state.checked += 1;
        let bounds = source_bounds(transform, aabb);
        let seen = if unrestricted || scene_hidden || touches(&state.open, bounds) {
            u32::MAX
        } else {
            let index = state
                .index
                .as_ref()
                .expect("restricted views have an index");
            match test_draw(
                &mut pvs.bypass_change_detection().tested,
                bounds,
                (index, &rows, state.view_epoch),
                &mut state.stack,
            ) {
                Ok((seen, answer)) => {
                    state.reused += usize::from(answer == Answer::Reused);
                    state.listed += usize::from(answer == Answer::Listed);
                    seen
                }
                Err(error) => {
                    state.error = Some(format!("{error:#}"));
                    u32::MAX
                }
            }
        };
        let culled = seen == 0;
        pvs.bypass_change_detection().seen = seen;
        if pvs.culled != culled {
            pvs.culled = culled;
        }
        state.culled += usize::from(culled);
        let desired = if scene_hidden || culled {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *draw != desired {
            *draw = desired;
        }
    }
    state.views = rows;
}

/// A camera that looks from elsewhere (the water's mirror, a monitor) draws nothing that only
/// another one's eye sees, as every view of Source has a list of its own.
fn keep_apart(
    mut visibility: ResMut<SourceVisibility>,
    draws: Query<&PvsDraw>,
    mut cameras: Query<&mut VisibleEntities>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    let visibility = &mut *visibility;
    visibility.kept_apart = 0;
    if visibility.unrestricted || visibility.views.len() < 2 {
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

/// The point (Source units) whose PVS an active world view sees: its `PvsEye`, else its camera
/// when it draws world layers; `None` for other views.
fn view_point(
    camera: &Camera,
    transform: &GlobalTransform,
    layers: Option<&RenderLayers>,
    eye: Option<&PvsEye>,
    world_layers: &RenderLayers,
) -> Option<glam::Vec3> {
    if !camera.is_active {
        return None;
    }
    if let Some(eye) = eye {
        return Some(eye.0);
    }
    layers
        .unwrap_or(&RenderLayers::default())
        .intersects(world_layers)
        .then(|| glam::Vec3::from_array(crate::bevy_to_source(transform.translation()).to_array()))
}

/// World-space bounds of a draw's current `Aabb`, as a Source-space center and half extent.
fn source_bounds(transform: &GlobalTransform, aabb: &Aabb) -> (glam::Vec3, glam::Vec3) {
    let affine = transform.affine();
    let center = affine.transform_point3a(aabb.center);
    let matrix = affine.matrix3;
    let extent = matrix.x_axis.abs() * aabb.half_extents.x
        + matrix.y_axis.abs() * aabb.half_extents.y
        + matrix.z_axis.abs() * aabb.half_extents.z;
    (
        glam::Vec3::from_array(crate::bevy_to_source(Vec3::from(center)).to_array()),
        glam::Vec3::from_array(crate::bevy_to_source(Vec3::from(extent)).abs().to_array()),
    )
}

#[cfg(test)]
pub(crate) fn test_index(front: i16) -> VisibilityIndex {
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    fn tree(front: i16) -> VisibilityIndex {
        test_index(front)
    }
    #[test]
    fn brush_depth_keeps_blockers_when_the_view_has_no_reliable_row() {
        let eye = glam::Vec3::X * 50.;
        let source = |cluster, disabled| SourceVisibility::new(Ok(tree(cluster)), disabled);
        assert!(source(0, true).brush_view(eye, &[]).is_none());
        assert!(source(-1, false).brush_view(eye, &[]).is_none());
        let mut pvs = source(0, false);
        assert!(pvs.brush_view(glam::Vec3::NAN, &[]).is_none());
        assert!(pvs.brush_view(eye, &[]).is_some());
        let opened = [modkit_core::OpenedRegion {
            min: -glam::Vec3::ONE,
            max: glam::Vec3::ONE,
            anchor: eye,
        }];
        assert!(pvs.brush_view(eye, &opened).is_none());
    }

    #[test]
    fn draws_touching_an_opened_region_are_never_culled_by_pvs() {
        let open = [modkit_core::OpenedRegion {
            min: glam::Vec3::ZERO,
            max: glam::Vec3::splat(10.),
            anchor: glam::Vec3::splat(20.),
        }];
        let at = |c: f32| (glam::Vec3::splat(c), glam::Vec3::ONE);
        assert!(touches(&open, at(5.)) && touches(&open, at(10.5)));
        assert!(!touches(&open, at(12.)) && !touches(&[], at(5.)));
    }
    #[test]
    fn a_borrowed_pvs_point_in_solid_adds_no_view_but_a_camera_in_solid_fails_open() {
        let mut app = App::new();
        app.insert_resource(crate::gameplay::Gameplay::synthetic(default()))
            .insert_resource(SourceVisibility::new(Ok(tree(-1)), false));
        app.world_mut().spawn((
            Camera::default(),
            GlobalTransform::from_translation(-Vec3::X * 100.),
            RenderLayers::layer(0),
        ));
        let helper = app
            .world_mut()
            .spawn((
                Camera::default(),
                GlobalTransform::IDENTITY,
                RenderLayers::layer(0),
                PvsEye(glam::Vec3::X * 100.),
            ))
            .id();
        app.world_mut().run_system_once(present).unwrap();
        let state = app.world().resource::<SourceVisibility>();
        assert!(!state.unrestricted);
        assert_eq!(state.views.len(), 1);
        app.world_mut()
            .entity_mut(helper)
            .remove::<PvsEye>()
            .insert(GlobalTransform::from_translation(Vec3::X * 100.));
        app.world_mut().run_system_once(present).unwrap();
        assert!(app.world().resource::<SourceVisibility>().unrestricted);
    }

    #[test]
    fn a_new_view_unsettles_one_frame_and_borrows_the_first_open_point_ahead() {
        let mut visibility = SourceVisibility::new(Ok(tree(-1)), false);
        let (open, solid) = (glam::Vec3::X * -100., glam::Vec3::X * 100.);
        assert_eq!(visibility.prepare_view(open, glam::Vec3::X), None);
        assert!(visibility.new_view);
        visibility.begin(&[]);
        assert!(!visibility.new_view);
        let at = visibility.prepare_view(solid, -glam::Vec3::X).unwrap();
        assert!(at.x <= 0. && at.x > -20., "{at}");
        assert_eq!(visibility.prepare_view(solid, glam::Vec3::X), None);
    }

    #[test]
    fn a_window_draws_its_brush_though_the_map_hides_it() {
        let key = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        let brush = modkit_core::Entity {
            properties: vec![key("classname", "func_brush"), key("StartDisabled", "1")],
        };
        let mut app = App::new();
        app.insert_resource(crate::gameplay::Gameplay::synthetic(modkit_core::World {
            entities: vec![brush],
            ..default()
        }));
        app.insert_resource(SourceVisibility::new(Ok(tree(0)), false));
        let at = GlobalTransform::from_translation(Vec3::X * 100.);
        app.world_mut()
            .spawn((Camera::default(), at, RenderLayers::layer(0)));
        let bounds = Aabb {
            center: default(),
            half_extents: Vec3::ONE.into(),
        };
        let place = GlobalTransform::from_translation(Vec3::X * 10.);
        let draw = || (PvsDraw::default(), Visibility::Inherited, place, bounds);
        let plain = app
            .world_mut()
            .spawn((draw(), crate::rendering::SourceEntity(0)))
            .id();
        let window = crate::rendering::portal_windows::PortalWindowDraw(0);
        let window = app
            .world_mut()
            .spawn((draw(), crate::rendering::SourceEntity(0), window))
            .id();
        app.world_mut().run_system_once(present).unwrap();
        let seen = |id| *app.world().get::<Visibility>(id).unwrap();
        assert_eq!(seen(plain), Visibility::Hidden);
        assert_eq!(seen(window), Visibility::Inherited);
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
        // New views, unchanged bounds: cached cluster lists instead of tree walks.
        assert_eq!(app.world().resource::<SourceVisibility>().reused, 0);
        assert_eq!(app.world().resource::<SourceVisibility>().listed, 3);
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
        // During the variant warm-up nothing is PVS-culled; afterwards culling resumes.
        app.world_mut().resource_mut::<SourceVisibility>().index = Some(tree(0));
        app.world_mut()
            .insert_resource(crate::rendering::variant_warmup::VariantWarmup::new());
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Inherited
        );
        app.world_mut()
            .remove_resource::<crate::rendering::variant_warmup::VariantWarmup>();
        app.world_mut().run_system_once(present).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(back).unwrap(),
            Visibility::Hidden
        );
        // Helper predicates match cluster stability and point visibility.
        let vis = app.world().resource::<SourceVisibility>();
        assert!(vis.camera_cluster_stable(glam::Vec3::X * 100.));
        assert!(!vis.camera_cluster_stable(-glam::Vec3::X * 100.));
        assert!(vis.point_visible(glam::Vec3::X * 10.));
        assert!(!vis.point_visible(-glam::Vec3::X * 10.));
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
        let mirror =
            (world.spawn((Camera::default(), at, all, PvsEye(glam::Vec3::X * -100.)))).id();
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

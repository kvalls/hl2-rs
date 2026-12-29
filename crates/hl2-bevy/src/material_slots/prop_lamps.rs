//! The lamps that light static props when these are drawn (`modkit_core::lighting::PropLamps`), in
//! the lighting rows after the dynamic lights: the lamps laid out as a model's lights, four to a
//! slot, then the props' lists of them, four numbers to a row. A map whose static props have no such
//! lamps costs nothing; a lamp that flickers or is switched changes its own rows only.
use super::{DLIGHT_ROWS, MaterialSlots, lighting};
use crate::rendering::ModelLighting;
use bevy::{
    math::Vec4,
    prelude::{Local, Res, ResMut},
};
use modkit_core::lighting::{LightState, LightingData, PropLamps, StyleMark};
use std::sync::{Arc, Weak};

/// The first slot of the lamps, after those of models and the rows of the dynamic lights.
const LAMP_SLOT: usize = lighting::SLOTS + DLIGHT_ROWS.div_ceil(lighting::ROWS);
const LIST_ROW: usize = (LAMP_SLOT + PropLamps::LAMPS / 4) * lighting::ROWS;
pub(super) const TOTAL_ROWS: usize = LIST_ROW + PropLamps::NUMBERS / 4;

/// What the rows hold.
#[derive(Default)]
pub(super) struct Shown {
    map: Weak<LightingData>,
    lamps: PropLamps,
    mark: StyleMark,
}

pub(super) fn present(
    game: Option<Res<crate::gameplay::Gameplay>>,
    mut slots: ResMut<MaterialSlots>,
    mut shown: Local<Shown>,
) {
    let Some(game) = game else { return };
    let lamps = &game.world.prop_lamps;
    let Some(data) = game
        .world
        .lighting
        .as_ref()
        .filter(|_| !lamps.lamps.is_empty())
    else {
        return;
    };
    let same_map = shown.map.as_ptr() == Arc::as_ptr(data) && shown.lamps == *lamps;
    if same_map && !data.styles.changed_since(shown.mark) {
        return;
    }
    if !same_map {
        shown.map = Arc::downgrade(data);
        shown.lamps = lamps.clone();
        slots.set_light_rows(LIST_ROW, &list_rows(lamps));
    }
    shown.mark = lamps.mark(data);
    for (i, four) in lamps.lights(data).chunks(4).enumerate() {
        let four = LightState {
            lights: four.to_vec(),
            ..Default::default()
        };
        let rows = lighting::rows_of(&ModelLighting::from_state(&four, false));
        slots.set_light_rows((LAMP_SLOT + i) * lighting::ROWS, &rows);
    }
}

fn list_rows(lamps: &PropLamps) -> Vec<Vec4> {
    let number = |row: &[usize], i: usize| row.get(i).map_or(0., |&n| n as f32);
    let rows = lamps.lists.chunks(4);
    rows.map(|row| Vec4::from_array(std::array::from_fn(|i| number(row, i))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        app::{App, Update},
        math::Vec3,
    };
    use modkit_core::lighting::{EmitType, WorldLight};

    #[test]
    fn the_shader_reads_the_lamps_where_they_are_written() {
        let shader = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/shaders/source.wesl"
        ));
        for line in [
            format!("const LAMP_SLOT: i32 = {LAMP_SLOT};"),
            format!("const LAMP_LIST_ROW: u32 = {LIST_ROW}u;"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
    }

    #[test]
    fn a_switched_lamp_changes_its_rows_and_a_quiet_frame_none() {
        let lamp = |style: i32| WorldLight {
            origin: glam::Vec3::new(1., 2., 3.),
            intensity: glam::Vec3::new(8., 4., 2.),
            normal: glam::Vec3::ZERO,
            kind: EmitType::Point,
            style,
            stopdot: 0.,
            stopdot2: 0.,
            exponent: 0.,
            radius: 0.,
            attenuation: [0., 0., 1.],
            flags: 0,
        };
        let data = Arc::new(LightingData {
            lights: vec![lamp(0), lamp(33), lamp(34), lamp(35), lamp(36), lamp(37)],
            ..Default::default()
        });
        let world = modkit_core::World {
            lighting: Some(data.clone()),
            prop_lamps: PropLamps {
                lamps: vec![1, 2, 3, 4, 5],
                lists: vec![0, 4, 1, 2, 3],
            },
            ..Default::default()
        };
        let mut app = App::new();
        app.init_resource::<MaterialSlots>()
            .insert_resource(crate::gameplay::Gameplay::synthetic(world))
            .add_systems(Update, present);
        // The scene has set the styles that nobody uses to what they are worth.
        data.styles.set(&[1.; 64]);
        app.update();
        // The fifth lamp's color, in the second slot of lamps.
        let color = (LAMP_SLOT + 1) * lighting::ROWS + 15;
        let mut slots = app.world_mut().resource_mut::<MaterialSlots>();
        assert_eq!(slots.light_rows[color].truncate(), Vec3::new(8., 4., 2.));
        assert_eq!(slots.light_rows[LIST_ROW], Vec4::new(0., 4., 1., 2.));
        assert_eq!(slots.light_rows[LIST_ROW + 1], Vec4::new(3., 0., 0., 0.));
        slots.light_dirty = None;
        app.update();
        let mut values = [1.; 64];
        values[40] = 0.;
        data.styles.set(&values);
        app.update();
        let slots = app.world().resource::<MaterialSlots>();
        assert_eq!(slots.light_dirty, None, "none of the props' lamps");
        values[37] = 0.5;
        data.styles.set(&values);
        app.update();
        let slots = app.world().resource::<MaterialSlots>();
        assert_eq!(slots.light_rows[color].truncate(), Vec3::new(4., 2., 1.));
        let slot = (LAMP_SLOT + 1) * lighting::ROWS;
        assert_eq!(slots.light_dirty, Some((slot, slot + lighting::ROWS)));
    }
}

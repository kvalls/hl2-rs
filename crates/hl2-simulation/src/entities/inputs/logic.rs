//! Logic entities: `logic_relay`, `logic_branch`, `logic_case`, `logic_compare` and
//! `math_counter`.

use super::{Delivery, Scene};
use crate::entities::number;
use std::collections::BTreeSet;

/// The internal input name of CLogicRelay::Think, which rides the input queue: its leading NUL
/// keeps `ent_fire` and map outputs from reaching it.
pub(in crate::entities) const RELAY_THINK: &str = "\0relaythink";

impl Scene {
    /// CLogicRelay::Activate: a relay with OnSpawn outputs thinks 0.01 s after it comes to be,
    /// with the map or out of a template (Source SDK game/server/logicrelay.cpp).
    pub(in crate::entities) fn spawn_relay(&mut self, id: usize) {
        let mut outputs = self.states[id].outputs.iter();
        if outputs.any(|o| o.name.eq_ignore_ascii_case("OnSpawn")) {
            self.send_delayed(id, RELAY_THINK, "", 0.01);
        }
    }
}

/// CLogicRelay::Think: OnSpawn, disabled or not; a relay that fires once is gone after it.
fn relay_think(scene: &mut Scene, d: &Delivery) {
    scene.fire(d.id, "OnSpawn", d.id);
    if number(d.entity, "spawnflags", 0.) as u32 & 1 != 0 {
        scene.remove_now(d.id);
    }
}

/// Trigger, CancelPending. A relay that stays does not fire again before its last delayed
/// output is out (CLogicRelay::InputTrigger's EnableRefire), unless it allows fast retriggers
/// (spawnflag 2).
pub(super) fn relay(scene: &mut Scene, d: &Delivery) -> bool {
    let (id, p) = (d.id, d.pending);
    match d.input {
        "trigger" => {
            if scene.states[id].enabled && p.due >= scene.states[id].timer_at {
                scene.fire(id, "OnTrigger", p.activator);
                let flags = number(d.entity, "spawnflags", 0.) as u32;
                let state = &mut scene.states[id];
                if flags & 1 != 0 {
                    state.enabled = false;
                } else if flags & 2 == 0 {
                    state.timer_at = scene.time + state.longest_delay("OnTrigger") + 0.001;
                }
            }
        }
        // CLogicRelay::InputCancelPending: g_EventQueue.CancelEvents(this).
        "cancelpending" => {
            scene
                .queue
                .retain(|q| q.caller != id || q.input == RELAY_THINK);
            scene.states[id].timer_at = 0.;
        }
        RELAY_THINK => relay_think(scene, d),
        _ => return false,
    }
    true
}

/// SetValue, Toggle, their ...Test forms, Test.
pub(super) fn branch(scene: &mut Scene, d: &Delivery) -> bool {
    let (input, id, p) = (d.input, d.id, d.pending);
    match input {
        "setvalue" | "setvaluetest" => scene.states[id].value = d.value,
        "toggle" | "toggletest" => {
            scene.states[id].value = f32::from(scene.states[id].value == 0.);
        }
        "test" => {}
        _ => return false,
    }
    if input.ends_with("test") {
        scene.fire(
            id,
            if scene.states[id].value != 0. {
                "OnTrue"
            } else {
                "OnFalse"
            },
            p.activator,
        );
    }
    true
}

/// InValue, PickRandom, PickRandomShuffle.
pub(super) fn case(scene: &mut Scene, d: &Delivery) -> bool {
    let (input, id, p) = (d.input, d.id, d.pending);
    match input {
        "invalue" => {
            let matched = (1..=16)
                .find(|i| d.entity.get(&format!("Case{i:02}")) == Some(p.parameter.as_str()));
            scene.fire(
                id,
                &matched.map_or("OnDefault".into(), |i| format!("OnCase{i:02}")),
                p.activator,
            );
        }
        "pickrandom" | "pickrandomshuffle" => {
            let cases = scene.states[id]
                .outputs
                .iter()
                .filter_map(|o| {
                    o.name
                        .strip_prefix("OnCase")
                        .and_then(|n| n.parse::<usize>().ok())
                })
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            if !cases.is_empty() {
                scene.random = scene
                    .random
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1);
                let chosen = if input == "pickrandomshuffle" {
                    let state = &mut scene.states[id];
                    let new_batch = state.shuffle.is_empty();
                    if new_batch {
                        state.shuffle = cases;
                    }
                    let candidates: Vec<_> = state
                        .shuffle
                        .iter()
                        .enumerate()
                        .filter(|(_, case)| {
                            !new_batch
                                || state.shuffle.len() == 1
                                || Some(**case) != state.last_shuffle
                        })
                        .map(|(index, _)| index)
                        .collect();
                    let index = candidates[(scene.random >> 32) as usize % candidates.len()];
                    let case = state.shuffle.swap_remove(index);
                    state.last_shuffle = Some(case);
                    case
                } else {
                    cases[(scene.random >> 32) as usize % cases.len()]
                };
                scene.fire(id, &format!("OnCase{chosen:02}"), p.activator);
            }
        }
        _ => return false,
    }
    true
}

/// SetValue, SetCompareValue, SetValueCompare, Compare: what the value is against CompareValue
/// (CLogicCompare::DoCompare).
pub(super) fn compare(scene: &mut Scene, d: &Delivery) -> bool {
    const AGAINST: &str = "comparevalue";
    let (id, activator) = (d.id, d.pending.activator);
    match d.input {
        "setvalue" | "setvaluecompare" => scene.states[id].value = d.value,
        "setcomparevalue" => {
            (scene.keyvalue_overrides).insert((id, AGAINST.into()), d.value.to_string());
        }
        "compare" => {}
        _ => return false,
    }
    if matches!(d.input, "compare" | "setvaluecompare") {
        let value = scene.states[id].value;
        let set = scene.keyvalue_overrides.get(&(id, AGAINST.into()));
        let against = set
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| number(d.entity, AGAINST, 0.));
        if value == against {
            scene.fire_value(id, "OnEqualTo", value, activator);
        } else {
            scene.fire_value(id, "OnNotEqualTo", value, activator);
            let side = if value > against {
                "OnGreaterThan"
            } else {
                "OnLessThan"
            };
            scene.fire_value(id, side, value, activator);
        }
    }
    true
}

/// Add, Subtract, Multiply, Divide, SetValue, SetValueNoFire, GetValue.
pub(super) fn counter(scene: &mut Scene, d: &Delivery) -> bool {
    let (input, id, p, value) = (d.input, d.id, d.pending, d.value);
    if input == "getvalue" {
        scene.fire_value(id, "OnGetValue", scene.states[id].value, p.activator);
        return true;
    }
    if !matches!(
        input,
        "add" | "subtract" | "multiply" | "divide" | "setvalue" | "setvaluenofire"
    ) {
        return false;
    }
    let min = number(d.entity, "min", 0.);
    let max = number(d.entity, "max", 0.);
    let old = scene.states[id].value;
    let mut next = match input {
        "add" => old + value,
        "subtract" => old - value,
        "multiply" => old * value,
        "divide" if value == 0. => old,
        "divide" => old / value,
        _ => value,
    };
    if max > min {
        next = next.clamp(min, max);
    }
    scene.states[id].value = next;
    if input != "setvaluenofire" {
        scene.fire_value(id, "OutValue", next, p.activator);
        if max > min && next >= max && old < max {
            scene.fire(id, "OnHitMax", p.activator);
        }
        if max > min && next <= min && old > min {
            scene.fire(id, "OnHitMin", p.activator);
        }
    }
    true
}

/// math_remap's InValue: from in1..in2 to out1..out2; one outside in1..in2 goes on along the same
/// line, unless it is ignored (spawnflag 1) or the result is clamped (spawnflag 2).
pub(super) fn remap(scene: &mut Scene, d: &Delivery) -> bool {
    if d.input != "invalue" {
        return false;
    }
    let key = |key| number(d.entity, key, 0.);
    let (a, b) = (key("in1"), key("in2"));
    let (low, high) = if a == b {
        (0., 1.)
    } else {
        (a.min(b), a.max(b))
    };
    let (from, to) = (key("out1"), key("out2"));
    let flags = key("spawnflags") as u32;
    let (value, inside) = (d.value, (low..=high).contains(&d.value));
    if inside || flags & 1 == 0 {
        let mut out = from + (value - low) * (to - from) / (high - low);
        if flags & 2 != 0 {
            out = out.max(from).min(to);
        }
        scene.fire_value(d.id, "OutValue", out, d.pending.activator);
    }
    true
}

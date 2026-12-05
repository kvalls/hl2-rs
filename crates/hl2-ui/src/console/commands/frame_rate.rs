//! `fps_max` and `engine_no_focus_sleep`: the frame-rate cvars the host paces frames from.

use super::{Outcome, Spec};
use crate::console::frame_rate::FPS_MAX_FLOOR;
use crate::console::Console;

/// Prints the value without an argument, otherwise parses and stores one number.
fn number_cvar(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
    set: impl FnOnce(&mut Console, f32),
) -> Outcome {
    match args {
        [] => {
            let value = console.cvar_value(spec.name).unwrap_or_default();
            console.log(format!("\"{}\" = \"{value}\"", spec.name));
        }
        [value] => {
            let value = value.parse::<f32>().map_err(|_| spec.usage())?;
            if !value.is_finite() {
                return Err(spec.usage());
            }
            set(console, value);
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn fps_max(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    number_cvar(console, spec, args, |console, value| {
        // Like retail, the limit is written back to the cvar.
        console.frame_rate.fps_max = value;
        if value > 0. && value < FPS_MAX_FLOOR && !console.cheats {
            console.log(
                "sv_cheats is 0 and fps_max is being limited to a minimum of 30 (or set to 0).",
            );
            console.frame_rate.fps_max = FPS_MAX_FLOOR;
        }
    })
}

pub(super) fn fps_max_value(console: &Console) -> Option<String> {
    Some(console.frame_rate.fps_max.to_string())
}

pub(super) fn engine_no_focus_sleep(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
) -> Outcome {
    number_cvar(console, spec, args, |console, value| {
        console.frame_rate.no_focus_sleep_ms = value.max(0.);
    })
}

pub(super) fn engine_no_focus_sleep_value(console: &Console) -> Option<String> {
    Some(console.frame_rate.no_focus_sleep_ms.to_string())
}

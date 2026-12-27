//! Cheats and entities: `sv_cheats`, the cheat commands it gates, entity creation and inputs,
//! NPC AI switches and the player position.

use super::{Outcome, Spec};
use crate::console::{vector, Console, Effect};
use source_ui::console::command::boolean;

/// `Err` unless `sv_cheats` is on.
fn cheat(console: &Console, spec: &Spec) -> Result<(), String> {
    if console.cheats {
        Ok(())
    } else {
        Err(format!("Can't use {} without sv_cheats 1", spec.name))
    }
}

pub(super) fn sv_cheats(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.is_empty() {
        console.log(format!("\"sv_cheats\" = \"{}\"", u8::from(console.cheats)));
    } else if args.len() == 1 {
        console.cheats = boolean(&args[0]).ok_or_else(|| spec.usage())?;
        if !console.cheats {
            console.infinite_aux_power = false;
        }
        console.log(format!("sv_cheats {}", u8::from(console.cheats)));
    } else {
        return Err(spec.usage());
    }
    Ok(None)
}

pub(super) fn sv_cheats_value(console: &Console) -> Option<String> {
    Some(u8::from(console.cheats).to_string())
}

/// A 0/1 console flag: prints it without an argument, otherwise sets and echoes it.
fn bool_cvar(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
    flag: fn(&mut Console) -> &mut bool,
) -> Outcome {
    match args {
        [] => {
            let value = u8::from(*flag(console));
            console.log(format!("\"{}\" = \"{value}\"", spec.name));
        }
        [arg] => {
            let value = boolean(arg).ok_or_else(|| spec.usage())?;
            *flag(console) = value;
            console.log(format!("{} {}", spec.name, u8::from(value)));
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn ladder_use_only(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.ladder_use_only)
}

pub(super) fn ladder_use_only_value(console: &Console) -> Option<String> {
    Some(u8::from(console.ladder_use_only).to_string())
}

pub(super) fn squad_allow_use(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.squad_allow_use)
}

pub(super) fn squad_allow_use_value(console: &Console) -> Option<String> {
    Some(u8::from(console.squad_allow_use).to_string())
}

/// `smoothstairs` (retail default 1): ease the view height over steps.
pub(super) fn smooth_stairs(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.smooth_stairs)
}

pub(super) fn smooth_stairs_value(console: &Console) -> Option<String> {
    Some(u8::from(console.smooth_stairs).to_string())
}

/// `cl_ejectbrass` (retail default 1): eject viewmodel brass/shotgun shells while shooting.
pub(super) fn eject_brass(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.eject_brass)
}

pub(super) fn eject_brass_value(console: &Console) -> Option<String> {
    Some(u8::from(console.eject_brass).to_string())
}

/// `fog_enable` (retail default 1): draw world fog (`env_fog_controller`).
pub(super) fn fog_enable(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.fog_enable)
}

pub(super) fn fog_enable_value(console: &Console) -> Option<String> {
    Some(u8::from(console.fog_enable).to_string())
}

/// `fog_enableskybox` (retail default 1): draw 3D-skybox fog (`sky_camera`).
pub(super) fn fog_enableskybox(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.fog_enableskybox)
}

pub(super) fn fog_enableskybox_value(console: &Console) -> Option<String> {
    Some(u8::from(console.fog_enableskybox).to_string())
}

/// `dsp_off` (retail default 0): disable soundscape room DSP effects.
pub(super) fn dsp_off(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    bool_cvar(console, spec, args, |c| &mut c.dsp_off)
}

pub(super) fn dsp_off_value(console: &Console) -> Option<String> {
    Some(u8::from(console.dsp_off).to_string())
}

/// `dsp_volume` (retail default 1.0): scale room DSP wet reverb level (`0..1`).
pub(super) fn dsp_volume(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [] => console.log(format!("\"{}\" = \"{}\"", spec.name, console.dsp_volume)),
        [arg] => {
            let value = arg.parse::<f32>().map_err(|_| spec.usage())?;
            if !value.is_finite() {
                return Err(spec.usage());
            }
            console.dsp_volume = value.clamp(0., 1.);
            console.log(format!("{} {}", spec.name, console.dsp_volume));
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn dsp_volume_value(console: &Console) -> Option<String> {
    Some(console.dsp_volume.to_string())
}

/// `hud_drawhistory_time` (retail default 5): seconds pickup history entries remain visible.
pub(super) fn hud_drawhistory_time(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [] => console.log(format!(
            "\"{}\" = \"{}\"",
            spec.name, console.hud_drawhistory_time
        )),
        [arg] => {
            let value = arg.parse::<f32>().map_err(|_| spec.usage())?;
            if !value.is_finite() {
                return Err(spec.usage());
            }
            console.hud_drawhistory_time = value.max(0.);
            console.log(format!("{} {}", spec.name, console.hud_drawhistory_time));
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn hud_drawhistory_time_value(console: &Console) -> Option<String> {
    Some(console.hud_drawhistory_time.to_string())
}

/// `rope_wind_dist` (retail default 1000): distance from a rope within which wind gusts apply.
pub(super) fn rope_wind_dist(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [] => {
            console.log(format!(
                "\"{}\" = \"{}\"",
                spec.name, console.rope_wind_dist
            ));
        }
        [arg] => {
            let value = arg.parse::<f32>().map_err(|_| spec.usage())?;
            if !value.is_finite() {
                return Err(spec.usage());
            }
            console.rope_wind_dist = value.max(0.);
            console.log(format!("{} {}", spec.name, console.rope_wind_dist));
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn rope_wind_dist_value(console: &Console) -> Option<String> {
    Some(console.rope_wind_dist.to_string())
}

/// `+use`, `-use` (Source SDK `game/client/in_main.cpp`): the Use key without a keyboard; not
/// cheats. The key number a binding adds is ignored.
pub(super) fn use_key(_: &mut Console, spec: &Spec, _args: &[String]) -> Outcome {
    Ok(Some(Effect::Use(spec.name == "+use")))
}

/// `toggle_zoom` toggles HEV suit zoom (`CHL2_Player::ToggleZoom`; not a cheat).
pub(super) fn toggle_zoom(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(Effect::ToggleZoom))
}

/// `god` toggles player invulnerability (cheat).
pub(super) fn god(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    cheat(console, spec)?;
    Ok(Some(Effect::God))
}

/// `buddha` toggles clamping lethal player damage at 1 HP (cheat).
pub(super) fn buddha(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    cheat(console, spec)?;
    Ok(Some(Effect::Buddha))
}

/// `kill` slays the player (`CC_Player_Kill`; allowed without `sv_cheats` in single-player).
pub(super) fn kill(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(Effect::Kill))
}

/// `phys_swap` switches between the Gravity Gun and the previous weapon.
pub(super) fn phys_swap(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(Effect::PhysSwap))
}

/// `cl_drawhud` / `sv_infinite_aux_power` (`0`/`1`, cheat to modify).
fn cheat_bool_cvar(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
    flag: fn(&mut Console) -> &mut bool,
) -> Outcome {
    if args.len() == 1 {
        cheat(console, spec)?;
    }
    bool_cvar(console, spec, args, flag)
}

/// `sv_infinite_aux_power` (`0`/`1`, cheat to modify): prevent HEV auxiliary power drain.
pub(super) fn sv_infinite_aux_power(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
) -> Outcome {
    cheat_bool_cvar(console, spec, args, |c| &mut c.infinite_aux_power)
}

pub(super) fn sv_infinite_aux_power_value(console: &Console) -> Option<String> {
    Some(u8::from(console.infinite_aux_power).to_string())
}

/// `cl_drawhud` (`0`/`1`, cheat to modify): toggles drawing the gameplay HUD.
pub(super) fn cl_drawhud(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    cheat_bool_cvar(console, spec, args, |c| &mut c.draw_hud)
}

pub(super) fn cl_drawhud_value(console: &Console) -> Option<String> {
    Some(u8::from(console.draw_hud).to_string())
}

/// `impulse 50` queues a squad command and `impulse 100` toggles the flashlight
/// (neither is a cheat); `impulse 101` grants the loadout (a cheat).
pub(super) fn impulse(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [n] if n == "50" => Ok(Some(Effect::Commander)),
        [n] if n == "100" => Ok(Some(Effect::Flashlight)),
        [n] if n == "101" => {
            cheat(console, spec)?;
            Ok(Some(Effect::Loadout))
        }
        _ => Err(spec.usage()),
    }
}

/// `give <classname>` (Source SDK `game/server/client.cpp` CC_Player_Give): a cheat in multiplayer
/// only, so always allowed in this single-player game.
pub(super) fn give(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [class] if !class.is_empty() => Ok(Some(Effect::Give(class.to_ascii_lowercase()))),
        _ => Err(spec.usage()),
    }
}

/// `global_set <globalname> <state>` (Source SDK `game/server/logicentities.cpp`): set a global
/// entity state (0=off, 1=on, 2=dead).
pub(super) fn global_set(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let [name, state] = args else {
        return Err(spec.usage());
    };
    if name.is_empty() {
        return Err(spec.usage());
    }
    let Ok(state) = state.parse::<i32>() else {
        return Err(spec.usage());
    };
    if !(0..=2).contains(&state) {
        return Err(spec.usage());
    }
    cheat(console, spec)?;
    Ok(Some(Effect::GlobalSet {
        name: name.clone(),
        state,
    }))
}

/// `noclip` (Source SDK `game/server/client.cpp` CC_Player_NoClip): a toggle that ignores its
/// arguments.
pub(super) fn noclip(console: &mut Console, spec: &Spec, _args: &[String]) -> Outcome {
    cheat(console, spec)?;
    Ok(Some(Effect::Noclip))
}

/// `npc_create`, `npc_create_aimed`, `prop_physics_create` and `ent_create`: cheats the host's
/// NPC console runs.
pub(super) fn create(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    cheat(console, spec)?;
    npc_command(spec, args)
}

/// Not a cheat: it only picks the weapon for the next `npc_create`.
pub(super) fn npc_create_equipment(
    _console: &mut Console,
    spec: &Spec,
    args: &[String],
) -> Outcome {
    npc_command(spec, args)
}

fn npc_command(spec: &Spec, args: &[String]) -> Outcome {
    // Re-quote arguments with spaces (ent_create angles "0 90 0").
    Ok(Some(Effect::NpcCommand(
        std::iter::once(spec.name.to_owned())
            .chain(args.iter().map(|a| {
                if a.is_empty() || a.contains(char::is_whitespace) {
                    format!("\"{a}\"")
                } else {
                    a.clone()
                }
            }))
            .collect::<Vec<_>>()
            .join(" "),
    )))
}

pub(super) fn ai_disable(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    cheat_toggle(console, spec, args, Effect::AiDisable)
}

pub(super) fn notarget(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    cheat_toggle(console, spec, args, Effect::Notarget)
}

/// A cheat that toggles something and takes no arguments.
fn cheat_toggle(console: &mut Console, spec: &Spec, args: &[String], effect: Effect) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    cheat(console, spec)?;
    Ok(Some(effect))
}

pub(super) fn getpos(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(Effect::Getpos))
}

pub(super) fn setpos(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let value = vector(args).ok_or_else(|| spec.usage())?;
    cheat(console, spec)?;
    Ok(Some(Effect::Setpos {
        x: value.x,
        y: value.y,
        z: (args.len() == 3).then_some(value.z),
    }))
}

pub(super) fn setang(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let value = vector(args).ok_or_else(|| spec.usage())?;
    cheat(console, spec)?;
    if value.z != 0. {
        return Err("setang: camera roll is not implemented; use zero roll".into());
    }
    Ok(Some(Effect::Setang(value)))
}

pub(super) fn ent_fire(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let usage = || spec.usage();
    cheat(console, spec)?;
    if args.is_empty() || args.len() > 4 || args[0].is_empty() {
        return Err(usage());
    }
    let delay = args
        .get(3)
        .map_or(Ok(0.), |s| s.parse::<f64>())
        .map_err(|_| usage())?;
    if !delay.is_finite() || delay < 0. {
        return Err("ent_fire: delay must be finite and nonnegative".into());
    }
    let input = args.get(1).map_or("Use", String::as_str);
    if input.is_empty() {
        return Err(usage());
    }
    Ok(Some(Effect::Fire {
        target: args[0].clone(),
        input: input.into(),
        parameter: args.get(2).cloned().unwrap_or_default(),
        // Desktop ent_fire parses an integer delay; map I/O keeps fractions.
        delay: delay.trunc(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_disable_and_notarget_are_cheat_toggles_without_arguments() {
        for (name, effect) in [
            ("ai_disable", Effect::AiDisable),
            ("notarget", Effect::Notarget),
        ] {
            let mut console = Console::default();
            assert_eq!(console.submit(name), vec![]);
            let line = format!("sv_cheats 1; {name}; {name} 1");
            assert_eq!(console.submit(&line), vec![effect]);
        }
    }

    #[test]
    fn global_set_requires_cheats_and_a_valid_state() {
        let mut console = Console::default();
        assert_eq!(console.submit("global_set gordon_invulnerable 0"), vec![]);
        assert_eq!(
            console.submit(
                "sv_cheats 1; global_set gordon_invulnerable 0; global_set foo 2; global_set bar 3"
            ),
            vec![
                Effect::GlobalSet {
                    name: "gordon_invulnerable".into(),
                    state: 0,
                },
                Effect::GlobalSet {
                    name: "foo".into(),
                    state: 2,
                },
            ]
        );
    }

    #[test]
    fn toggle_zoom_emits_effect_without_cheats_and_rejects_extra_args() {
        let mut console = Console::default();
        assert_eq!(console.submit("toggle_zoom"), vec![Effect::ToggleZoom]);
        assert_eq!(
            console.submit("+use; -use"),
            vec![Effect::Use(true), Effect::Use(false)]
        );
        assert_eq!(console.submit("toggle_zoom 1"), vec![]);
    }

    #[test]
    fn god_buddha_kill_phys_swap_and_cl_drawhud_respect_cheat_gating() {
        let mut console = Console::default();
        assert_eq!(console.submit("god"), vec![]);
        assert_eq!(console.submit("buddha"), vec![]);
        assert_eq!(console.submit("cl_drawhud 0"), vec![]);
        assert!(console.draw_hud);
        assert_eq!(console.submit("kill"), vec![Effect::Kill]);
        assert_eq!(console.submit("phys_swap"), vec![Effect::PhysSwap]);
        assert_eq!(
            console.submit("sv_cheats 1; god; buddha; cl_drawhud 0"),
            vec![Effect::God, Effect::Buddha]
        );
        assert!(!console.draw_hud);
        assert_eq!(console.cvar_value("cl_drawhud").as_deref(), Some("0"));

        let mut aux = Console::default();
        assert_eq!(aux.submit("sv_infinite_aux_power 1"), vec![]);
        assert!(!aux.infinite_aux_power);
        assert_eq!(
            aux.cvar_value("sv_infinite_aux_power").as_deref(),
            Some("0")
        );
        assert_eq!(aux.submit("sv_cheats 1; sv_infinite_aux_power 1"), vec![]);
        assert!(aux.infinite_aux_power);
        assert_eq!(
            aux.cvar_value("sv_infinite_aux_power").as_deref(),
            Some("1")
        );
        assert_eq!(aux.submit("sv_cheats 0"), vec![]);
        assert!(!aux.infinite_aux_power);
        assert_eq!(
            aux.cvar_value("sv_infinite_aux_power").as_deref(),
            Some("0")
        );
    }
}

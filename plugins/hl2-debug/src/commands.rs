//! Debug commands use the shared console dispatcher and a bounded host interface.
use source_ui::console::command::{Arg, Context, Outcome, Spec, boolean, parse};
/// Default radius (Source units) for `npc_dump` when called with no arguments.
pub const DEFAULT_NPC_DUMP_RADIUS: f32 = 512.0;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum NpcDumpQuery {
    Nearby(f32),
    Entity(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MapDumpQuery {
    Page(usize),
    Near { point: [f32; 3], radius: f32 },
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Request {
    ViewmodelDebugMode(bool),
    ViewmodelTweakReset,
    BackgroundDebugMode(bool),
    BackgroundBlurOpacity(u8),
    BackgroundMapFov(Option<f32>),
    UiDump,
    /// `say_context`: a message with a snapshot (`crate::messages`).
    AgentMessage(String),
    /// `prompt` (`crate::prompt`): what the agent is to do.
    Prompt(String),
    PromptCancel,
    GetposFeet,
    /// `setpos_eyes`: x and y, and z unless it stays.
    SetposEyes([f32; 2], Option<f32>),
    NpcDump(NpcDumpQuery),
    MapDump(MapDumpQuery),
    /// What a pixel of the last screenshot shows.
    DebugPick([f32; 2]),
    /// The geometry overlay: 0 off, 1 what is under the crosshair, 2 also the rest of the screen,
    /// 3 instead what NPCs move by.
    DebugGeometry(u8),
    /// `debug_overlay`, already saved.
    DebugOverlay(u8),
    /// `debug_spawn_menu`: open or close it.
    SpawnMenu,
    AgentResume,
    AgentRestoreEquipment(crate::agent::equipment::Equipment),
    AgentCaption(String),
    AgentRcon,
    AiEnable(Option<bool>),
    SpawnAt(SpawnAt),
    OnMapLoaded(Option<String>),
    Caption {
        line: String,
        objective: bool,
    },
    Objectives(crate::objectives::command::Command),
    PerfRecord(crate::perf_record::Command),
    /// `drone` (`crate::drone`).
    Drone(crate::drone::Command),
}
/// Most positions one `spawn_at` takes.
pub const MAX_SPAWN_BATCH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnClearance {
    Ground,
    Air,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpawnAt {
    pub class: String,
    /// One spawn per position, in order; the options apply to each.
    pub origins: Vec<[f32; 3]>,
    pub name: Option<String>,
    pub model: Option<String>,
    pub equipment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<SpawnClearance>,
}

impl SpawnAt {
    pub(crate) fn valid(&self) -> bool {
        !self.class.is_empty()
            && (self.clearance.is_none()
                || (self.class.starts_with("npc_") && self.model.is_none()))
            && (1..=MAX_SPAWN_BATCH).contains(&self.origins.len())
            && self
                .origins
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() < 65536.)
    }
}

/// `<class> pos x y z [pos x y z ...] [targetname n] [model p] [additionalequipment w]`: space
/// separated keyword arguments like the SDK's `ent_create` key/value pairs; `pos` repeats.
fn parse_spawn_at(args: &[String]) -> Option<SpawnAt> {
    let (class, mut rest) = args.split_first()?;
    let mut request = SpawnAt {
        class: class.to_ascii_lowercase(),
        origins: Vec::new(),
        name: None,
        model: None,
        equipment: None,
        clearance: None,
    };
    while let Some((key, tail)) = rest.split_first() {
        if key.eq_ignore_ascii_case("pos") {
            let [x, y, z, after @ ..] = tail else {
                return None;
            };
            request
                .origins
                .push([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?]);
            rest = after;
            continue;
        }
        let (value, after) = tail.split_first()?;
        if key.eq_ignore_ascii_case("clearance") {
            let clearance = match value.to_ascii_lowercase().as_str() {
                "ground" => SpawnClearance::Ground,
                "air" => SpawnClearance::Air,
                _ => return None,
            };
            if request.clearance.replace(clearance).is_some() {
                return None;
            }
            rest = after;
            continue;
        }
        let field = match key.to_ascii_lowercase().as_str() {
            "targetname" => &mut request.name,
            "model" => &mut request.model,
            "additionalequipment" => &mut request.equipment,
            _ => return None,
        };
        if field.replace(value.clone()).is_some() {
            return None;
        }
        rest = after;
    }
    request.valid().then_some(request)
}

fn spawn_at<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let request = parse_spawn_at(args).ok_or_else(|| spec.usage())?;
    Ok(Some(C::effect(Request::SpawnAt(request))))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStatus {
    Clear,
    Token(&'static str),
    Text(String),
}

pub trait Host: Context {
    fn effect(request: Request) -> Self::Effect;
    fn log(&mut self, message: impl Into<String>);
    fn has_background_context(&self) -> bool;
    fn background_mode(&self) -> bool;
    fn set_background_mode(&mut self, on: bool);
    /// `background_force_default_blur`: the saved choice and setting it (the effect applies it).
    fn standard_background(&self) -> bool;
    fn set_standard_background(&mut self, on: bool) -> Self::Effect;
    fn background_opacity(&self) -> u8;
    fn set_background_opacity(&mut self, opacity: u8);
    fn debug_geometry(&self) -> u8;
    fn set_debug_geometry(&mut self, mode: u8);
    /// Refuses a command that needs `sv_cheats 1`.
    fn require_cheats(&self, command: &str) -> Result<(), String>;
    fn current_chat_mode(&self) -> Option<usize>;
    fn focus_background(&mut self);
    fn agent_status(&mut self, speaker: &str, status: AgentStatus) -> Option<String>;
    fn chat_mode(&mut self, mode: Option<usize>) -> Result<(), String>;
    fn named_remote_chat(&mut self, speaker: &str, text: &str) -> bool;
    /// Show the main menu over whatever runs.
    fn show_main_menu(&mut self);
}
const fn command<C: Host>(
    name: &'static str,
    help: &'static str,
    args: &'static [Arg<C::Names>],
    run: source_ui::console::command::Handler<C>,
) -> Spec<C> {
    Spec {
        name,
        help,
        args,
        run,
        value: None,
        setting: None,
    }
}
const fn cvar<C: Host>(
    name: &'static str,
    help: &'static str,
    args: &'static [Arg<C::Names>],
    run: source_ui::console::command::Handler<C>,
    value: source_ui::console::command::Value<C>,
) -> Spec<C> {
    Spec {
        name,
        help,
        args,
        run,
        value: Some(value),
        setting: None,
    }
}
const fn named_chat_spec<C: Host>() -> Spec<C> {
    command(
        "say_as",
        "say_as <speaker> <text>: send named chat over RCON",
        &[Arg::Free],
        say_as,
    )
}

const fn restore_equipment_spec<C: Host>() -> Spec<C> {
    command(
        "agent_restore_equipment",
        "agent_restore_equipment <snapshot>: restore a player snapshot from agent_resume",
        &[Arg::Free],
        agent_restore_equipment,
    )
}

const fn caption_spec<C: Host>() -> Spec<C> {
    command(
        "caption",
        "caption <text>: show text as a subtitle on the game HUD, whatever the closed-caption setting",
        &[Arg::Free],
        caption,
    )
}

/// `caption <text>`: the words joined as typed; caption tags such as `<clr:r,g,b>` pass through.
fn caption<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let text = args.join(" ");
    if text.trim().is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(C::effect(Request::Caption {
        line: text,
        objective: false,
    })))
}

const fn on_map_loaded_spec<C: Host>() -> Spec<C> {
    command(
        "on_map_loaded",
        "on_map_loaded [\"line\"]: run a console line once the next map has loaded; no argument prints it, \"\" clears it",
        &[Arg::Free],
        on_map_loaded,
    )
}

const fn map_dump_spec<C: Host>() -> Spec<C> {
    command(
        "map_dump",
        "map_dump [page <first_id>|near <x> <y> <z> <radius>]: list map entities by ID or nearest live origin",
        &[
            Arg::Values(&["page", "near"]),
            Arg::Free,
            Arg::Free,
            Arg::Free,
            Arg::Free,
        ],
        map_dump,
    )
}

const fn ui_dump_spec<C: Host>() -> Spec<C> {
    command(
        "ui_dump",
        "ui_dump: print the UI state (windows, focus, menus, map, position) as one JSON line",
        &[],
        ui_dump,
    )
}

const fn getpos_feet_spec<C: Host>() -> Spec<C> {
    command(
        "getpos_feet",
        "getpos_feet: print the player feet origin as setpos/setang (paste-ready for playtest plans; retail getpos prints the eye)",
        &[],
        getpos_feet,
    )
}

const fn setpos_eyes_spec<C: Host>() -> Spec<C> {
    command(
        "setpos_eyes",
        "setpos_eyes <x> <y> [z]: move the player so that the eye is there, as getpos prints it (cheat; setpos takes the feet)",
        &[Arg::Free, Arg::Free, Arg::Free],
        setpos_eyes,
    )
}

const fn debug_pick_spec<C: Host>() -> Spec<C> {
    command(
        "debug_pick",
        "debug_pick <x> <y>: the brush a pixel of the last screenshot shows (its bounds, sides, materials, texture repeat and the point)",
        &[Arg::Free, Arg::Free],
        debug_pick,
    )
}

const fn debug_geometry_spec<C: Host>() -> Spec<C> {
    cvar(
        "debug_geometry",
        "debug_geometry [0|1|2|3]: outline and describe the brush or prop under the crosshair (1), and outline every other one on the screen (2): brushes orange, props and items cyan, NPCs yellow with red hitboxes; or what NPCs move by (3): nodes and links green on the ground, light blue in the air, magenta to climb, violet to jump, dark red after a failure, grey when off; NPC colliders yellow, what stopped one red, what touches it pink, what it stands on white",
        &[Arg::Values(&["0", "1", "2", "3"])],
        debug_geometry,
        debug_geometry_value,
    )
}

const fn npc_dump_spec<C: Host>() -> Spec<C> {
    command(
        "npc_dump",
        "npc_dump [radius|id <entity>]: print nearby (default 512 u) or one entity's NPC AI and goal state as one JSON line",
        &[Arg::Free, Arg::Free],
        npc_dump,
    )
}

pub const fn specs<C: Host>() -> [Spec<C>; 24] {
    [
        command(
            "viewmodel_debug_mode",
            "viewmodel_debug_mode <0|1>: toggle the runtime viewmodel tuning overlay (gameplay map only)",
            &[Arg::Values(&["0", "1"])],
            viewmodel_debug_mode,
        ),
        command(
            "viewmodel_tweak_reset",
            "viewmodel_tweak_reset: zero the selected weapon's framing offsets (viewmodel_debug_mode 1 only)",
            &[],
            viewmodel_tweak_reset,
        ),
        command(
            "background_debug_mode",
            "background_debug_mode <0|1>: toggle background visual debug mode (background map/blur only)",
            &[Arg::Values(&["0", "1"])],
            background_debug_mode,
        ),
        cvar(
            "background_blur_opacity",
            "background_blur_opacity [0..100]: query or set blur background overlay opacity (background_debug_mode 1 only)",
            &[Arg::Free],
            background_blur_opacity,
            background_blur_opacity_value,
        ),
        command(
            "background_map_fov",
            "background_map_fov [degrees]: query or set background map field of view",
            &[Arg::Free],
            background_map_fov,
        ),
        ui_dump_spec::<C>(),
        getpos_feet_spec::<C>(),
        setpos_eyes_spec::<C>(),
        map_dump_spec::<C>(),
        npc_dump_spec::<C>(),
        debug_pick_spec::<C>(),
        debug_geometry_spec::<C>(),
        command(
            "spawn_at",
            "spawn_at <class> pos <x> <y> <z> [pos <x> <y> <z> ...] [targetname name] [model path] [additionalequipment weapon] [clearance ground|air]: one spawn per pos, up to 32",
            &[
                Arg::Free,
                Arg::Values(&["pos"]),
                Arg::Free,
                Arg::Free,
                Arg::Free,
            ],
            spawn_at,
        ),
        on_map_loaded_spec::<C>(),
        caption_spec::<C>(),
        command("mainmenu", "mainmenu: show the main menu", &[], mainmenu),
        cvar(
            "chat_mode",
            "chat_mode <0|1|2|3>: no prefix, say, say_context, or prompt",
            &[Arg::Values(CHAT_MODES)],
            chat_mode,
            chat_mode_value,
        ),
        named_chat_spec::<C>(),
        command(
            "agent_status",
            "agent_status [--speaker <name>] <thinking|waiting|clear|text>: set the temporary remote chat status",
            &[Arg::Values(&["thinking", "waiting", "clear"])],
            agent_status,
        ),
        command(
            "agent_resume",
            "agent_resume: print the launch arguments that restart at this map, view and open menus",
            &[],
            agent_resume,
        ),
        restore_equipment_spec::<C>(),
        command(
            "agent_rcon",
            "agent_rcon: allow a local agent to connect to this running game",
            &[],
            agent_rcon,
        ),
        command(
            "ai_enable",
            "ai_enable [0|1]: switch the NPC AI think loop explicitly (toggles without an argument; retail has only ai_disable)",
            &[Arg::Values(&["0", "1"])],
            ai_enable,
        ),
        cvar(
            crate::standard_background::SETTING,
            "background_force_default_blur [0|1]: query or force the standard background blur artwork and field of view on wide frames",
            &[Arg::Values(&["0", "1"])],
            background_force_default_blur,
            background_force_default_blur_value,
        ),
    ]
}
fn viewmodel_debug_mode<C: Host>(
    _console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    match args {
        [value] => Ok(Some(C::effect(Request::ViewmodelDebugMode(
            boolean(value).ok_or_else(|| spec.usage())?,
        )))),
        _ => Err(spec.usage()),
    }
}

fn viewmodel_tweak_reset<C: Host>(
    _console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    if args.is_empty() {
        Ok(Some(C::effect(Request::ViewmodelTweakReset)))
    } else {
        Err(spec.usage())
    }
}

fn background_debug_mode<C: Host>(
    console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    let [value] = args else {
        return Err(spec.usage());
    };
    let Some(on) = boolean(value) else {
        return Err(spec.usage());
    };
    if on {
        if !console.has_background_context() {
            console.log("background_debug_mode needs a background map or loading blur; start or return to the main menu.");
            return Ok(None);
        }
        console.set_background_mode(true);
        console.log("background_debug_mode 1");
        console.focus_background();
        Ok(Some(C::effect(Request::BackgroundDebugMode(true))))
    } else {
        console.set_background_mode(false);
        console.log("background_debug_mode 0");
        Ok(Some(C::effect(Request::BackgroundDebugMode(false))))
    }
}

fn background_blur_opacity<C: Host>(
    console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    if args.is_empty() {
        console.log(format!(
            "\"background_blur_opacity\" = \"{}\"",
            console.background_opacity()
        ));
        return Ok(None);
    }
    let [value] = args else {
        return Err(spec.usage());
    };
    if !console.background_mode() {
        console.log("background_blur_opacity requires background_debug_mode 1.");
        return Ok(None);
    }
    let opacity: u8 = parse(value).map_err(|_| spec.usage())?;
    if opacity > 100 {
        return Err(spec.usage());
    }
    console.set_background_opacity(opacity);
    console.log(format!("background_blur_opacity {opacity}"));
    Ok(Some(C::effect(Request::BackgroundBlurOpacity(opacity))))
}

fn background_map_fov<C: Host>(
    _console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    if args.is_empty() {
        return Ok(Some(C::effect(Request::BackgroundMapFov(None))));
    }
    let [value] = args else {
        return Err(spec.usage());
    };
    let deg: f32 = parse(value).map_err(|_| spec.usage())?;
    if !(1.0..=170.0).contains(&deg) {
        return Err(spec.usage());
    }
    Ok(Some(C::effect(Request::BackgroundMapFov(Some(deg)))))
}

fn ui_dump<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    if args.is_empty() {
        Ok(Some(C::effect(Request::UiDump)))
    } else {
        Err(spec.usage())
    }
}

fn debug_pick<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let [x, y] = args else {
        return Err(spec.usage());
    };
    let number = |v: &str| parse::<f32>(v).ok().filter(|v| v.is_finite() && *v >= 0.);
    match (number(x), number(y)) {
        (Some(x), Some(y)) => Ok(Some(C::effect(Request::DebugPick([x, y])))),
        _ => Err(spec.usage()),
    }
}

fn debug_geometry_value<C: Host>(console: &C) -> Option<String> {
    Some(console.debug_geometry().to_string())
}

fn background_blur_opacity_value<C: Host>(console: &C) -> Option<String> {
    Some(console.background_opacity().to_string())
}

fn chat_mode_value<C: Host>(console: &C) -> Option<String> {
    console.current_chat_mode().map(|mode| mode.to_string())
}

fn background_force_default_blur_value<C: Host>(console: &C) -> Option<String> {
    Some(u8::from(console.standard_background()).to_string())
}

fn debug_geometry<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    match args {
        [] => {
            console.log(format!(
                "\"{}\" = \"{}\"",
                spec.name,
                console.debug_geometry()
            ));
            Ok(None)
        }
        [mode] => match parse::<u8>(mode) {
            Ok(mode @ 0..=3) => {
                console.set_debug_geometry(mode);
                console.log(format!("{} {mode}", spec.name));
                Ok(Some(C::effect(Request::DebugGeometry(mode))))
            }
            _ => Err(spec.usage()),
        },
        _ => Err(spec.usage()),
    }
}

/// `getpos_feet`: the feet-origin twin of retail `getpos`, for copying into a plan's
/// `setpos` without the eye-height lift.
fn getpos_feet<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    if args.is_empty() {
        Ok(Some(C::effect(Request::GetposFeet)))
    } else {
        Err(spec.usage())
    }
}

fn setpos_eyes<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let numbers: Option<Vec<f32>> = args
        .iter()
        .map(|v| parse::<f32>(v).ok().filter(|v| v.is_finite()))
        .collect();
    let (at, z) = match numbers.as_deref() {
        Some(&[x, y]) => ([x, y], None),
        Some(&[x, y, z]) => ([x, y], Some(z)),
        _ => return Err(spec.usage()),
    };
    console.require_cheats(spec.name)?;
    Ok(Some(C::effect(Request::SetposEyes(at, z))))
}

fn map_dump<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let query = match args {
        [] => MapDumpQuery::Page(0),
        [page, id] if page.eq_ignore_ascii_case("page") => {
            MapDumpQuery::Page(parse(id).map_err(|_| spec.usage())?)
        }
        [near, x, y, z, radius] if near.eq_ignore_ascii_case("near") => {
            let number = |v: &str| parse::<f32>(v).map_err(|_| spec.usage());
            let point = [number(x)?, number(y)?, number(z)?];
            let radius = number(radius)?;
            if !point.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius <= 0. {
                return Err(spec.usage());
            }
            MapDumpQuery::Near { point, radius }
        }
        _ => return Err(spec.usage()),
    };
    Ok(Some(C::effect(Request::MapDump(query))))
}

fn npc_dump<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let query = match args {
        [] => NpcDumpQuery::Nearby(DEFAULT_NPC_DUMP_RADIUS),
        [radius] => {
            let r: f32 = radius.parse().map_err(|_| spec.usage())?;
            if !r.is_finite() || r <= 0.0 {
                return Err(spec.usage());
            }
            NpcDumpQuery::Nearby(r)
        }
        [kw, id] if kw.eq_ignore_ascii_case("id") => {
            let entity: usize = id.parse().map_err(|_| spec.usage())?;
            NpcDumpQuery::Entity(entity)
        }
        _ => return Err(spec.usage()),
    };
    Ok(Some(C::effect(Request::NpcDump(query))))
}

fn mainmenu<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    console.show_main_menu();
    Ok(None)
}

const CHAT_MODES: &[&str] = &["0", "1", "2", "3"];

fn chat_mode<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let mode = match args {
        [] => None,
        [value] => Some(
            CHAT_MODES
                .iter()
                .position(|&item| item == value)
                .ok_or_else(|| spec.usage())?,
        ),
        _ => return Err(spec.usage()),
    };
    console.chat_mode(mode)?;
    Ok(None)
}

fn say_as<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let [speaker, message @ ..] = args else {
        return Err(spec.usage());
    };
    if message.is_empty() || !console.named_remote_chat(speaker, &message.join(" ")) {
        return Err(spec.usage());
    }
    Ok(None)
}

fn agent_status<C: Host>(console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let (speaker, args) = match args {
        [option, speaker, rest @ ..]
            if option == "--speaker" && crate::agent::valid_speaker(speaker) =>
        {
            (speaker.as_str(), rest)
        }
        [option, ..] if option == "--speaker" => return Err(spec.usage()),
        _ => (hl2_ui::console::remote::RCON_SPEAKER, args),
    };
    if args.is_empty() {
        return Err(spec.usage());
    }
    let status = match args {
        [value] if value == "thinking" => AgentStatus::Token("#HL2RS_AgentThinking"),
        [value] if value == "waiting" => AgentStatus::Token("#HL2RS_AgentWaiting"),
        [value] if value == "clear" => AgentStatus::Clear,
        _ => {
            let text = args.join(" ");
            if text.trim().is_empty() {
                return Err(spec.usage());
            }
            AgentStatus::Text(text)
        }
    };
    Ok(console
        .agent_status(speaker, status)
        .map(|line| C::effect(Request::AgentCaption(line))))
}

fn agent_resume<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    if args.is_empty() {
        Ok(Some(C::effect(Request::AgentResume)))
    } else {
        Err(spec.usage())
    }
}

fn agent_restore_equipment<C: Host>(
    _console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    let [token] = args else {
        return Err(spec.usage());
    };
    let equipment =
        crate::agent::equipment::Equipment::decode(token).ok_or_else(|| spec.usage())?;
    Ok(Some(C::effect(Request::AgentRestoreEquipment(equipment))))
}

fn agent_rcon<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    if args.is_empty() {
        Ok(Some(C::effect(Request::AgentRcon)))
    } else {
        Err(spec.usage())
    }
}

/// `on_map_loaded ["line"]`: run one console line once the next gameplay map has loaded (no
/// argument prints the pending line, `""` clears it). Retail scripts have no such wait; maps use
/// `logic_auto` OnMapSpawn instead.
fn on_map_loaded<C: Host>(
    _console: &mut C,
    _spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    let line = (!args.is_empty()).then(|| args.join(" "));
    Ok(Some(C::effect(Request::OnMapLoaded(line))))
}

fn ai_enable<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let value = match args {
        [] => None,
        [value] => Some(boolean(value).ok_or_else(|| spec.usage())?),
        _ => return Err(spec.usage()),
    };
    Ok(Some(C::effect(Request::AiEnable(value))))
}

fn background_force_default_blur<C: Host>(
    console: &mut C,
    spec: &Spec<C>,
    args: &[String],
) -> Outcome<C::Effect> {
    match args {
        [] => {
            let value = u8::from(console.standard_background());
            console.log(format!("\"{}\" = \"{value}\"", spec.name));
            Ok(None)
        }
        [value] => {
            let on = boolean(value).ok_or_else(|| spec.usage())?;
            console.log(format!("{} {}", spec.name, u8::from(on)));
            Ok(Some(console.set_standard_background(on)))
        }
        _ => Err(spec.usage()),
    }
}

impl Host for hl2_ui::console::Console {
    fn effect(request: Request) -> hl2_ui::console::Effect {
        hl2_ui::console::Effect::Extension(serde_json::to_value(request).expect("debug request"))
    }
    fn log(&mut self, message: impl Into<String>) {
        self.log(message);
    }
    fn has_background_context(&self) -> bool {
        self.has_background_context()
    }
    fn background_mode(&self) -> bool {
        self.presentation.capture_menu_navigation
    }
    fn standard_background(&self) -> bool {
        crate::standard_background::forced(&self.config.video)
    }
    fn set_standard_background(&mut self, on: bool) -> hl2_ui::console::Effect {
        crate::standard_background::set_forced(self, on)
    }
    fn set_background_mode(&mut self, on: bool) {
        self.presentation.capture_menu_navigation = on;
        if on && self.presentation.background_opacity.is_none() {
            self.presentation.background_opacity = Some(50);
        }
    }
    fn background_opacity(&self) -> u8 {
        self.presentation.background_opacity.unwrap_or(50)
    }
    fn set_background_opacity(&mut self, opacity: u8) {
        self.presentation.background_opacity = Some(opacity);
    }
    fn debug_geometry(&self) -> u8 {
        self.extensions
            .session_value("debug_geometry")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }
    fn set_debug_geometry(&mut self, mode: u8) {
        self.extensions
            .set_session_value("debug_geometry", mode.to_string());
    }
    fn require_cheats(&self, command: &str) -> Result<(), String> {
        match self.cheats {
            true => Ok(()),
            false => Err(format!("Can't use {command} without sv_cheats 1")),
        }
    }
    fn current_chat_mode(&self) -> Option<usize> {
        crate::chat_mode::current(self)
    }
    fn chat_mode(&mut self, mode: Option<usize>) -> Result<(), String> {
        crate::chat_mode::configure(self, mode)
    }
    fn named_remote_chat(&mut self, speaker: &str, text: &str) -> bool {
        if !self.remote.from_rcon || !crate::agent::valid_speaker(speaker) {
            return false;
        }
        self.publish_remote_chat(format!("{speaker}: {text}"));
        true
    }
    fn show_main_menu(&mut self) {
        self.set_mode(hl2_ui::console::Mode::MainMenu);
    }

    fn agent_status(&mut self, speaker: &str, status: AgentStatus) -> Option<String> {
        let text = match status {
            AgentStatus::Clear => {
                self.clear_snapshot();
                return None;
            }
            AgentStatus::Token(token) => self.resources().localization.text(token),
            AgentStatus::Text(text) => text,
        };
        let line = format!("{speaker}: {text}");
        self.log_snapshot_with_level(source_ui::console::panel::Level::ChatRemote, line.clone());
        (self.remote.from_rcon && !self.console_shown()).then_some(line)
    }
    fn focus_background(&mut self) {
        self.focus_base();
    }
}

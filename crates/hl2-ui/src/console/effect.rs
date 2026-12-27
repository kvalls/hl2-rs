//! What a console command asks of the host, and the map it may name.

#[derive(Debug, PartialEq)]
pub enum Effect {
    /// An opaque contribution event, interpreted by an application-installed handler.
    Extension(serde_json::Value),
    Loadout,
    /// `give <classname>` (CC_Player_Give): the item or weapon straight into the inventory.
    Give(String),
    /// `global_set <globalname> <state>` (logicentities.cpp): set a global state (0=off, 1=on, 2=dead).
    GlobalSet {
        name: String,
        state: i32,
    },
    /// ai_disable (CC_AI_Disable): toggle the AI, Source's messages.
    AiDisable,
    /// notarget (CC_Notarget_f): toggle whether NPCs sense the player, Source's messages.
    Notarget,
    /// npc_create / npc_create_aimed / npc_create_equipment / prop_physics_create /
    /// ent_create, the whole line.
    NpcCommand(String),
    /// noclip (CC_Player_NoClip): toggle collision-free flight; arguments are ignored.
    Noclip,
    Getpos,
    Setpos {
        x: f32,
        y: f32,
        z: Option<f32>,
    },
    Setang(glam::Vec3),
    Map(String),
    /// Start an installed chapter in its selected game.
    ChapterMap(GameMap),
    Fire {
        target: String,
        input: String,
        parameter: String,
        delay: f64,
    },
    Quit,
    ApplyConfig(Box<crate::config::Config>),
    /// Load a game's main-menu background map and show the main menu over it.
    MainMenuMap(GameMap),
    /// `impulse 100`: the flashlight toggles (CBasePlayer::ImpulseCommands).
    Flashlight,
    /// `impulse 50`: the squad commander press (CHL2_Player::CommanderMode).
    Commander,
    /// `toggle_zoom`: toggle HEV suit zoom (`CHL2_Player::ToggleZoom`).
    ToggleZoom,
    /// `+use` / `-use`: the Use key goes down and stays down until it goes up (IN_UseDown,
    /// IN_UseUp).
    Use(bool),
    /// `god`: toggle player invulnerability (`CC_God_f`).
    God,
    /// `buddha`: toggle lethal-damage clamp at 1 HP (`CC_Buddha_f`).
    Buddha,
    /// `kill`: suicide (`CC_Player_Kill`).
    Kill,
    /// `phys_swap`: switch to the Gravity Gun or back to the previous weapon.
    PhysSwap,
    /// `screenshot`: save the next game frame (the host picks the file).
    Screenshot,
    /// Play a UI sound cue (e.g. button hover or release activation).
    PlaySound(String),
    /// Play a full-screen video file (Bink `.bik`) with optional exit command upon completion or skip.
    PlayVideo {
        filename: String,
        exit_command: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
    },
    /// Read a console script (`cfg/<filename>.cfg`) off the frame thread; the host delivers
    /// the bytes via `Console::complete_exec`.
    Exec {
        request: String,
        path: String,
    },
    /// An effect of a command the remote console delayed (`wait`, an alias or an exec'd file):
    /// the host handles it as remote, so local-only requests stay refused.
    Remote(Box<Effect>),
}

/// A map of one installed game, named by the game's installation folder (`hl2`, `episodic`,
/// `ep2`, `lostcoast`): Half-Life 2 and Lost Coast both ship a `background01`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameMap {
    pub game: String,
    pub map: String,
}

impl GameMap {
    pub fn new(game: impl Into<String>, map: impl Into<String>) -> Self {
        Self {
            game: game.into(),
            map: map.into(),
        }
    }
}

/// getpos output (Source SDK `game/client/view.cpp`): the view (eye) origin and the view
/// angles in Source's convention (positive pitch looks down), as `setpos`/`setang` take them.
/// Pasting it back lifts the player by the eye height, since `setpos` places the feet, as in
/// retail. The developer overlay prints the same line so its numbers match getpos.
pub fn getpos_text(eye: [f32; 3], pitch: f32, yaw: f32) -> String {
    let [x, y, z] = eye;
    format!("setpos {x:.6} {y:.6} {z:.6}; setang {pitch:.6} {yaw:.6} 0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn getpos_text_uses_source_order_and_six_decimals() {
        assert_eq!(
            super::getpos_text([-715.2727, 2911., -761.5138], -13.393998, 1083.4136),
            "setpos -715.272705 2911.000000 -761.513794; setang -13.393998 1083.413574 0"
        );
    }
}

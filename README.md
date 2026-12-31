# HL2-RS

A standalone, partial Rust reconstruction of Half-Life 2 that reads maps, models, textures, animations and sounds from an installed copy. It does not load Valve's game or engine DLLs. The full campaign is not playable yet.

## Setup steps

1. **Install Half-Life 2 through Steam.** HL2-RS needs the files from your owned Steam PC copy (app 220). It reads those files in place; the rewrite does not include or download them.
2. **Build HL2-RS.** This repository contains source, not a ready-to-play executable. On Windows, install [Rust](https://rustup.rs/) using the MSVC toolchain, [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++** and a Windows SDK, and [Git](https://git-scm.com/downloads). Open PowerShell in the folder where you want the project and run:

   ```powershell
   git clone https://github.com/kvalls/hl2-rs.git
   cd hl2-rs
   .\scripts\build-bevy.ps1
   .\launch-bevy.cmd
   ```

   If PowerShell blocks the build script, use `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-bevy.ps1` for that command. On macOS, install Rust and the Xcode command-line tools (`xcode-select --install`), then follow the [macOS build instructions](#macos). See [Platforms](#platforms) for tested systems.
3. **Let HL2-RS find the game.** It searches Steam and additional Steam libraries automatically. If the installation is ready, the game starts. If it cannot find usable files, a **Locate Half-Life 2** window opens: use **Browse...**, type or paste the folder path, or choose **Retry detection** after installing/moving the game.
4. **Choose the folder and Continue.** Select `Half-Life 2` or its `hl2` subfolder. To locate it yourself, open Steam > Half-Life 2 > Properties > Installed Files > Browse. HL2-RS checks the requested map (if any) and representative required content, explains missing files, and remembers the selected location. For damaged/incomplete content, use Steam's [Verify integrity of game files](https://help.steampowered.com/en/faqs/view/0C48-FCBD-DA71-93EB). This startup check is not a complete integrity scan.
5. **Launch again whenever you want to playtest.** Double-click `launch-bevy.cmd` on Windows, or run `./launch-bevy.sh` on macOS. Rust is only needed to build/rebuild. It opens the main menu; start a game from it (or pass `--map d1_trainstation_02`), click the game window to capture the mouse, use WASD to move, and Escape to pause/release the mouse. Campaign completion remains unfinished.

Map loading overlaps independent resource preparation. The menu keeps its loading cover while the background's shaders warm up, with a bounded wait. Background audio and authored scene clocks start together when audio is ready. Switching maps cancels superseded work. Gameplay waits for its complete audio and scene resources. Immutable decoded sounds are reused across maps with bounded caches that distinguish game and BSP-pak overrides. See [loading design and ownership](docs/gameui.md#map-loading-critical-path-and-resource-ownership-2026-10-30) and [performance evidence](docs/performance.md).


For the builds you play, `./launch-bevy.sh --dist` (Windows: `.\launch-bevy.cmd --dist`, or `.\scripts\build-bevy.ps1 -Dist`) uses the `dist` profile: on an Apple M1 Pro about 4% less CPU work per frame and 1-3% lower frame time at Low, nothing measurable at Max where the GPU limits the frame, for a build of about 5 minutes; Windows is **not tested**. A later launch without `--dist` on macOS or Linux returns to the release profile.

On macOS every build gives its frame threads the highest interactive scheduling class (performance cores under load: in a CPU-saturated crowd test about 17% lower mean frame time) and opts out of App Nap. Game Mode needs the game to run from an application bundle, which the packaged `bin/` is not; measured full screen under load it brought no frame-time gain on top of the thread priority (optimization backlog O35). Windows priority is backlog O34.

To change the remembered folder, run `.\launch-bevy.cmd --setup` (macOS: `./launch-bevy.sh --setup`). If a remembered folder stops working, HL2-RS retries Steam discovery and opens setup if necessary. `--game PATH` takes priority over `HL2_ROOT`, then the remembered folder, then Steam discovery; explicit overrides apply to that launch and are not automatically saved. Correct or unset an outdated `HL2_ROOT` so it does not keep overriding your saved choice.

The folder preference is stored in `%LOCALAPPDATA%\hl2-rs\installation.json` on Windows, `~/Library/Application Support/hl2-rs/installation.json` on macOS, or `${XDG_CONFIG_HOME:-~/.config}/hl2-rs/installation.json` on Linux. `HL2_RS_CONFIG_DIR` selects an alternative settings directory. To reset setup, remove that file or use `--setup`. Automated runs can use `--no-setup` to return a text error instead of opening a window; bounded captures, movement scripts and `--no-focus` runs already do this unless `--setup` is explicit. The new setup screen has not yet been tested on macOS/Linux.

## Platforms

| Operating system | Status | Evidence |
| --- | --- | --- |
| Windows 11 64-bit (x86_64) | Primary tested platform | Owner builds, unit and owned-file tests, packaged replays/captures and native-game comparisons; CI runs on `windows-latest`. |
| macOS 15+ on Apple Silicon (aarch64, Metal) | Tested by a contributor | On an Apple M1 Pro: build, tests, and the packaged build (`./scripts/build-bevy.sh`, `./launch-bevy.sh`) running `d1_trainstation_02`, including the scripted dispenser, Metrocop sequence and queue, with exit code 0 ([PR #1](https://github.com/kvalls/hl2-rs/pull/1)). Background packaged replays and controlled captures pass; windowed checks and native comparisons are **not tested** (see [validation](docs/validation.md)). |
| Linux | **Not tested** | Install discovery looks in `~/.steam/steam` and `~/.local/share/Steam`, but neither a build nor the POSIX scripts have been run on Linux. No Linux test environment is available. |

## Runtime and development requirements

The packaged game needs its executable, the matching `bin/bevy-assets` shader folder,
your owned installed HL2 content, and the operating system's graphics/audio support.
It reads fonts from the owned content, with the bundled MIT ProggyClean fallback.
Windows uses its MSVC/UCRT runtime and graphics drivers; macOS uses Apple system
frameworks and Metal. Linux needs a working X11/Wayland desktop, graphics drivers
with a wgpu-supported backend (normally Vulkan), and the ALSA/udev system libraries.
Linux runtime behavior is **not tested** yet.

The game does not require FFmpeg, Python, Node.js, a mod loader, Valve engine DLLs,
or research tools. Movie playback has no Bink frame decoder yet and adds no movie
decoder dependency, so movies do not show; developer commentary is implemented.
Rust/Cargo and compiler toolchains are build requirements, not requirements for
running an already built package. The POSIX launcher can rebuild stale packages;
use `./launch-bevy.sh --no-build` or run `bin/hl2-bevy` directly when no build tools
are installed.

On Linux, setup's optional **Browse...** folder picker uses the `rfd` native-dialog
backend. Its documented runtime requirements are libdbus and a supported
GTK/GNOME/KDE XDG Desktop Portal backend, with Zenity used for dialogs/fallback.
These are desktop packages, not bundled game files. Typing the installation path
in setup, passing `--game`, or using automatic discovery avoids invoking Browse.
See the pinned [rfd backend requirements](https://docs.rs/rfd/0.17.2/rfd/#linux--bsd-backends).

Source builds need Git, Rust stable/Cargo, and the platform compiler tools:
Visual Studio C++ tools/Windows SDK on Windows, Xcode command-line tools on macOS,
and a C++ compiler plus pkg-config and development headers on Linux. Python 3,
rustfmt and Clippy are needed for the repository's validation scripts and the
optional `/hl2-session` skill scripts; `python3 scripts/checks/coverage.py`
optionally uses `rustup component add llvm-tools` (`llvm-profdata`, `llvm-cov`)
for on-demand line coverage of Bevy-free crates; none of these are game runtime
dependencies. Cargo library versions are locked in `Cargo.lock`.

For an Ubuntu/Debian source build, the initial dependency setup is:

```sh
sudo apt-get update
sudo apt-get install g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev libdbus-1-dev
./scripts/build-bevy.sh
./launch-bevy.sh --no-build
```

Install the graphics driver and desktop portal backend appropriate to the system;
package names differ between distributions. The library list follows the pinned
[Bevy Linux build requirements](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md).
The Linux commands are documented prerequisites, **not a locally verified build**.
CI defines native checks on Windows and Apple Silicon macOS; owned-content/rendering checks remain
separate from source-only CI.

## Branches and contributing

HL2-RS is a Bevy 0.20 / wgpu Rust rewrite. Owned asset readers, shared simulation and rendering are separated following [iw4L](https://github.com/vladtrc/iw4L). On 2026-10-07 the Bevy work was merged into `main` and the original Macroquad/OpenGL host was removed from it.

| Branch | Purpose | Pull requests |
| --- | --- | --- |
| `main` | The Bevy/wgpu rewrite: shared movement, entity/weapon simulation, choreography, animated presentation, model lighting, owned HUD/audio, sky and monitors. | Target this branch. |
| [macroquad-prototype](https://github.com/kvalls/hl2-rs/tree/macroquad-prototype) | Preserved snapshot of the original Macroquad prototype. | Historical reference only. |
| [bevy-migration](https://github.com/kvalls/hl2-rs/tree/bevy-migration) | The migration branch, frozen at the point it merged into `main`. | Historical reference only. |

The executable lives in `apps/hl2rs` (package `hl2-app`) and selects the optional plugins in `plugins/`, which build on the core crates; core never depends on a plugin ([plugins](docs/plugins.md)). `source-assets` reads Source formats, `modkit-core` owns shared contracts, player and pose math, `hl2-simulation` owns gameplay, physics and choreography, `source-ui` is the game-agnostic UI toolkit (canvas, fonts, widgets, dialog frames, window focus, `.res` layouts, the localization engine; what the Source SDK's `vgui_controls` is to every Source game), `hl2-ui` is Half-Life 2's own UI over it and over `hl2-simulation`: the HUD, menus and console, and `hl2-bevy` is the host. Bevy's default PBR materials do not recreate Source shaders or physics; those have their own implementations and comparisons. No speed or fidelity improvement is assumed solely from the engine. See [CONTRIBUTING](CONTRIBUTING.md) before opening a PR.

Build with `scripts/build-bevy.ps1` and run `launch-bevy.cmd`. Use `launch-bevy-1080p.cmd` for a 1920x1080 window or `launch-bevy-borderless.cmd` for the primary desktop resolution. The executable defaults to walking with the shared 15 ms `Player` controller and `Physics` collision queries; `--fly` or F2 enables flight. Escape opens the pause menu and releases the cursor; select Resume to continue. Tilde opens the developer console. Doors and physics props move with their colliders, entity clips and weapon viewmodels animate, and scene/weapon/projectile logic runs in the fixed step. F3 gives the developer loadout; E uses doors, slots/mouse wheel select weapons and mouse buttons fire/confirm. Owned ambient, scene, weapon and HUD cues play through Bevy audio. Owned sky backgrounds (HDR faces when present), miniature scenery, model-driven iris projection, facial flexes, lip sync and live `_rt_Camera` monitor feeds are rendered. Authored changelevel triggers carry the player's landmark-relative position, inventory and global flags. Eligible unparented citizens, Barney, Alyx and physics props can cross with health, equipment, squad membership or body motion. [Station and City 17 replays](docs/validation.md#campaign-entity-transfer-2026-12-17) cover a subset. Console `map` starts fresh. Full save and restore, global entity ownership and complete player transfer remain unfinished. Tick-based `--movement-script` fixtures record player/gameplay state and capture the final frame. For unattended runs, `--volume 0.01` sets the master volume and `--no-focus` opens the window without taking focus. See [Bevy instructions and milestones](docs/bevy-migration.md).

GPU skinning and conservative BSP PVS culling (alongside Bevy frustum culling) keep the tested station02 spawn at about 157-175 FPS uncapped at 1080p. Other views, native performance parity and sustained 144 FPS remain unverified; see [performance measurements](docs/performance.md). `launch-bevy.cmd --uncapped` presents without VSync for testing; `--profile` records bounded CPU stage measurements.

![HL2-RS Rust runtime rendering the trainstation with pistol, HUD and development diagnostics](docs/images/hl2-rs-trainstation.png)

Capture from the packaged Rust build on `d1_trainstation_02`, with F1 diagnostics and a developer weapon loadout. This is a rendering preview, not evidence of completed campaign gameplay. The screenshot depicts owned HL2 content; distributable game assets are not included.

Model-authored activity lookup now repairs unsupported implicit NPC idle labels, including Kleiner, while preserving explicit defaults and existing loaded poses. Scene GESTURE events now play as layered animations (Source delta/post layers, bone masks, autolayers, Faceposer tag timing) for actors such as Barney and Kleiner. A side-by-side comparison with the original game is in progress: Barney now spawns from his point_template and opens doors on his way to the desk, but NPC-touch triggers are still missing. Native AI scheduling, head/facial animation, lip sync and first-level staging remain incomplete.

## Build a fresh checkout

You need an owned, installed Steam PC copy of Half-Life 2, Rust stable, and the compiler tools for your platform listed in [Runtime and development requirements](#runtime-and-development-requirements). On Windows use the MSVC toolchain and Visual Studio C++ build tools with a Windows SDK. The renderer uses Bevy/wgpu (tested on Windows with the default backend); GPU and RAM minimums have not been measured. On macOS use `./scripts/build-bevy.sh` and `./launch-bevy.sh`; see [Platforms](#platforms) for what each system has been tested with.

The tested installation is Steam app 220, build `19307283`, patch `9912070`. Other game builds are unverified. Rust `1.100.0` was the last recorded toolchain (earlier checks used `1.99.0`). Cargo resolves the library versions in `Cargo.lock`; no external mod, loader or Source engine runtime is needed.

Private research now includes 42 selected native modules, 122,721 saved analysis entries and 10,752 separate temporary discovery entries. The audited consolidated database holds 133,473 distinct observed addresses with some pseudocode and preserves exact bytes, original failures and export variants. Reviewed names/types, Rust implementation and native verification remain separate; this research sets no completion flags. Full runtime scope, discovery, ABIs and behavior parity remain unverified. All native binaries, code, tools and databases remain outside this repository. See [research evidence](docs/research.md).

```powershell
git clone https://github.com/kvalls/hl2-rs.git
cd hl2-rs
.\scripts\build-bevy.ps1
.\launch-bevy.cmd
```

To leave out optional plugins on Windows, build with `.\scripts\build-bevy.ps1 -Plugins <list>`, using `advanced-options`, `debug-tools` or `none`. The repository contains source, not a prebuilt executable. Building creates `bin/hl2-bevy.exe` and its shader folder `bin/bevy-assets`. If PowerShell blocks the local build script, invoke `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-bevy.ps1` for that process. To uninstall, remove the checkout and optionally the folder preference listed in [Setup steps](#setup-steps); the game installation is read-only.

### macOS

On macOS (Apple Silicon / POSIX) with the Rust toolchain installed, use `./launch-bevy.sh` to build and launch the game. Steam installations in `~/Library/Application Support/Steam` are automatically discovered.

```bash
git clone https://github.com/kvalls/hl2-rs.git
cd hl2-rs
./launch-bevy.sh
```

`launch-bevy.sh` is an all-in-one launcher that manages builds automatically:
- **Automatic build & freshness check**: It checks whether `bin/hl2-bevy` exists and is up to date with respect to source files (`crates/`, `plugins/`, `apps/`), `Cargo.toml`, shader assets (`crates/hl2-bevy/assets`), git branch switches, and git commits.
- **Automatic target cleanup**: Before every build, `scripts/build-bevy.sh` and `scripts/build-bevy.ps1` prune stale workspace artifacts while preserving third-party caches, so the launcher, the agent session and manual builds all clean the same way. The cleaner holds Cargo-compatible locks for debug, release and dist throughout cleanup, then releases them before building. Busy targets and unsupported/network filesystems skip pruning; on Windows it also needs Python. Use `--no-clean` (`build-bevy.sh`, `launch-bevy.sh`) or `-NoClean` (`build-bevy.ps1`) to disable it; `--no-build` and up-to-date launches do not build or clean. Manual preview: `./scripts/clean-target.sh --stale --dry-run`.
- **Direct launch**: If the build is already up to date, it launches immediately without rebuilding.

Convenience launcher scripts:
- `./launch-bevy.sh` — launches the game with stored resolution/display settings or opens the main menu.
- `./launch-bevy-1080p.sh` — launches in a 1920x1080 window (`--windowed --width 1920 --height 1080`).
- `./launch-bevy-borderless.sh` — launches in borderless window mode (`--borderless`).

Common `launch-bevy.sh` arguments:
- `--rebuild` (or `--force-build`) — force a build before launching, even if build artifacts appear current.
- `--debug` (or `-d`) — build and run the debug profile instead of release.
- `--plugins <list>` — build and run with these comma-separated plugins (`advanced-options`, `debug-tools`) or `none`. Without it the last selection stays, also across automatic rebuilds; the first build has both.
- `--no-build` — launch the existing executable directly without checking for updates, cleaning or compiling.
- `--no-clean` — skip the stale-target cleanup that `scripts/build-bevy.sh` runs before a needed build.
- Any game arguments (such as `--map d1_trainstation_01`, `--setup`, `--game <path>`, `--fullscreen`, `--windowed`) are forwarded directly to the game binary.

To compile and package `bin/hl2-bevy` and the `bin/bevy-assets` shader folder without immediately launching the game, run `./scripts/build-bevy.sh`. The executable and shader folder must remain together.

## Play the current build

Double-click `launch-bevy.cmd` in this folder. It launches `bin/hl2-bevy.exe`, the packaged release build. Rust is needed only for rebuilding. Without `--map` (or when the requested map cannot be loaded) the game opens the main menu over the chapter-1 background map `background01`; a loadable `--map` starts gameplay directly. Options that need an immediately loaded map (`--position`, `--yaw`, `--pitch`, `--fly`, `--movement-script`, `--capture-live`, `--capture-burst`, `--capture-monitor`) make the launch fail with an error when no loadable `--map` is given. The main menu uses the installed `gamemenu.res` categories; Load Game, Achievements and Workshop are disabled placeholders (see [docs/gameui.md](docs/gameui.md)); EXTRAS opens the Extras submenu (Lost Coast and Workshop placeholder), and New Game opens a resource-driven chapter browser for Half-Life 2, Episode One, Episode Two, and Lost Coast. Select a chapter and use Start New Game (or Enter) to load its first map; all installed chapters are selectable. Chapter progress locking remains unfinished. Developer commentary is implemented; movie playback handles `playvideo` commands but has no decoder, so movies do not show; see docs/gameui.md for their current limitations. OPTIONS opens the Options dialog (Gameplay, Keyboard with its Advanced dialog, Mouse, Gamepad, Audio, Video with its Advanced dialog) laid out from the installed resources; unfinished or partial controls carry cyan development status hints, and unavailable controls are hidden per platform; settings are saved to `hl2-config.json` next to the executable. Dialog buttons follow the installed scheme colors, plus a slight hover fill that retail lacks on desktop, and keep a press while the pointer is dragged off and back; an open drop-down list takes all clicks until it closes (see docs/gameui.md sections 6a and 6b). On macOS the green full-screen button is recognized as the Full screen display mode (and leaving it as Windowed); applying settings that do not change resolution or display mode never touches the window (docs/gameui.md section 10; not tested by hand). Key and mouse-button bindings, mouse sensitivity/invert/filter/acceleration, difficulty, master and music volume, resolution and display mode take effect; the window starts in the stored display mode unless `--windowed`, `--fullscreen` or `--borderless` is given (runs with `--frames`, `--ticks`, `--capture` or `--movement-script` start windowed). Brightness (gamma) applies in every display mode with a live preview; The Closed captions setting shows subtitles or closed captions from the installed caption dictionaries for scene speech and sound scripts, also behind the main menu (VOX sentences such as HEV lines have none yet). HDR selects LDR without bloom, LDR with bloom, or full HDR. Model/texture/shadow detail, supported antialiasing, filtering, color correction and motion blur affect rendering; Advanced motion blur adds viewmodel animation blur to retail camera blur. Speaker setup, sound quality and spoken language remain stored-only; focus-loss muting is partial (see the cyan hints and docs/gameui.md).

```powershell
.\launch-bevy.cmd --map d1_trainstation_01
.\launch-bevy.cmd --game 'C:\Program Files (x86)\Steam\steamapps\common\Half-Life 2'
.\launch-bevy.cmd --borderless
.\launch-bevy.cmd --width 1920 --height 1080
```

Steam libraries are discovered automatically; `HL2_ROOT` can override discovery. Original assets are read in place. There are no bundled game assets, decompiler tools or native game DLLs in the runtime. No FAL account or credits are needed.

| Control | Action |
| --- | --- |
| WASD / mouse | Move / look; click the window to capture the mouse |
| Escape / tilde | Cancel weapon selection first; otherwise pause / open developer console |
| Space / Ctrl | Jump / crouch |
| Shift / Alt | Sprint / walk slowly |
| E | Use a door or button within reach |
| Left / right click, R | Primary / implemented secondary attack, reload |
| 1-6 / mouse wheel | Open/cycle owned weapons; either attack button confirms |
| Q | Switch to the previous weapon |
| F1 (`hl2-debug` plugin) | Developer overlay: off, one line at the top and bottom, or also the key hints (`debug_overlay 0`, `1`, `2`) |
| F2 (`hl2-debug` plugin) | Toggle flight, Space/Ctrl rise/fall (`debug_noclip`) |
| F3 (`hl2-debug` plugin) | Developer loadout: weapons, ammunition and the suit (`debug_loadout`) |
| F4 (`hl2-debug` plugin) | NPC and prop spawn menu (`debug_spawn_menu`) |
| F10 (`hl2-debug` plugin) | Quit at once, without the quit box (bound as `debug_quit`) |

The starting map normally has no player weapon. F3 is a test aid. It does not demonstrate campaign weapon acquisition. Some campaign scripts still block progression.

The pause menu has working Resume Game, Developer Console and Quit controls. The console completes commands, cvars and their arguments (installed maps, the loaded map's entity names and inputs) as you type, in a list under the line: Tab/Down and Shift+Tab/Up step through it, an empty line lists the command history (kept for the run as in retail; the `hl2-debug` plugin keeps it across runs), Ctrl+R searches it, and a help line shows the usage of the command being typed. Ctrl+W/U/K/E/L and Ctrl+arrows edit the line. Shift with arrows, Home or End selects text; Cmd+A, Cmd+C and Cmd+V on macOS (Ctrl+A, Ctrl+C and Ctrl+V elsewhere) select all, copy and paste, replacing the current selection when typing or pasting; `con_filter_enable`, `con_filter_text` and `con_timestamp` filter and stamp the output, and engine warnings appear in it. Console output can be followed from outside the game: `con_logfile <file>` (or `-condebug` for `console.log`) appends it to a file beside the settings file, and `-usercon +rcon_password <password>` starts Source's remote console (RCON) on `ip`:`hostport` (default `localhost:27015`), where any RCON client runs commands and gets their output back; `say <text>` shows a chat line in the console, and `screenshot` saves the next frame into `screenshots/` beside the settings file. `+command` words on the command line run at startup. `help <name>` describes a command and `find <text>` searches them. Enter `sv_cheats 1; impulse 101` to get the implemented weapons, ammunition and suit. Other supported commands include `noclip`, `getpos`, `setpos`, `setang`, `map`, `ent_fire`, `find`, `echo`, `clear`, `toggle`, `toggleconsole` and `quit`. `ent_fire <target> [input] [parameter] [delay]` sends normal entity I/O to named targets; its console delay uses whole seconds. Classname fallback and the full Source command registry are unfinished. Unsupported commands report an error. Save/load is unfinished; the Options dialog is described above. Player, weapon, entity and prop simulation pauses while the menu or console is open; ambient audio does not yet pause. The UI uses installed GameUI labels/colors and fonts read from the owned VFS, with the MIT ProggyClean fallback, but its layout is not an exact VGUI reconstruction.

## Non-retail features

HL2-RS includes deliberate extensions beyond retail Half-Life 2, built as optional
plugins that are on by default; see [plugins](docs/plugins.md). See the
[non-retail features guide](docs/non-retail-features.md) for controls, saved versus
temporary settings, and current limits.

| Feature | Where to find it |
| --- | --- |
| Advanced motion blur | Options > Video > Advanced > Motion Blur. Advanced adds weapon animation blur to retail camera blur. |
| Additional aspect ratios | Options > Video: Fit Display, Ultrawide 21:9, Super-ultrawide 32:9, Square 1:1, Portrait 3:4, 10:16 and 9:16. |
| 15-second keep/revert confirmation | Applying a different aspect-ratio choice, including Fit Display; same-aspect resolution changes currently do not prompt. |
| Vertical FOV slider | Options > Video > Advanced: Auto or an explicit gameplay vertical angle. |
| Viewmodel FOV slider | Options > Video > Advanced: the weapon camera's base FOV. |
| Viewmodel debug mode | Console: `viewmodel_debug_mode 1`; tune weapon FOV and position offsets for the current aspect profile. |
| Menu background debug mode | Console from the main menu: `background_debug_mode 1`; compare background FOV, blur opacity and chapter artwork. |
| Objectives and scenarios | Console: `objectives load cfg/manhack_trilogy.json` runs a standalone scenario; `objectives load <plan.json>` runs your own timed tasks (see [Objectives and scenarios](#objectives-and-scenarios)). |
| Live AI debug session | Invoke `/hl2-session` in Claude Code, Codex, or Gemini (see [Live AI debug session](#live-ai-debug-session-hl2-session)). |
| Performance tracing | Invoke `/hl2-performance-trace` in Claude Code, Codex, or Gemini (see [Performance tracing](#performance-tracing-hl2-performance-trace)). |

`background_force_default_blur 1` always selects the normal menu/loading blur
texture, even on wide frames; `0` restores aspect-based selection (the default).
Normal artwork keeps its authored 4:3 proportions by cropping the top and bottom
on wide frames. The background camera follows the same crop while enabled;
`0` preserves the existing camera FOV behavior. It is saved independently of debug mode. While background debug is enabled, `-`
toggles it and the overlay shows its state.

### Objectives and scenarios

The `hl2-debug` plugin (on by default) runs timed objective plans: a card at the top right
lists the tasks you can do now, with live progress, keys and timers, and every transition
is stamped into the run report. A **scenario** is a console script in `cfg/` that sets the
game up (map, loadout, spawns) and loads a plan. Every command below works in the console,
as a `+` launch argument and over RCON. Run the game from the repository root: plan and
`exec` paths are relative to the working directory, and `exec` reads its `cfg/` first.

**Run a scenario.** `objectives load cfg/manhack_trilogy.json` works from the main menu, on any
map or after a run: the plan's `map` field loads `d1_trainstation_02` fresh, its `on_start`
commands make the player mortal (`global_set gordon_invulnerable 0`), place and equip you,
spawn the manhacks, and run three stages whose outcomes give rewards (including reserve SMG
ammo) or punishments, stripping items and restoring invulnerability on completion. Load it again
to start over.

**Play the campaign.** `objectives load cfg/hl2_walkthrough.json` starts `d1_trainstation_01`
fresh with one task per map, through `d3_breen_01`. Each task's target is a box just
outside the map's level-change trigger, read from the trigger's brush. The box reaches 16
units sideways, 64 above and 8 below for the player's hull, plus 24 for one frame of travel,
so you reach it just before the trigger fires. The next task then loads its map with `map`,
so you arrive at the map's spawn without your carried items or position. Six exits are fired
by map scripts, not by touch. If one never fires, `objectives skip` moves on: the root's
`continue_on_failure` keeps the run going.

**Write a plan.** Try this JSON plan on `d1_trainstation_02` with the HEV suit
equipped and the flashlight off. See also `test-inputs/objectives/smoke.json`.

```json
{
  "title": "Flashlight tour",
  "start_mode": "on_gameplay",
  "on_finish": "keep_open",
  "steps": [
    {"id": "light", "label": "Turn on the flashlight %impulse 100%",
     "condition": {"flashlight": {"on": true, "require_change": true}}},
    {"id": "walk", "label": "Walk to the marker", "deadline_s": 60,
     "condition": {"reach": {"pos": [-3728, -700, 128], "radius": 48}},
     "on_complete": ["caption <clr:255,160,40>Found it."]}
  ]
}
```

- Steps run in order; `after: [ids]` unlocks a step by other steps instead, and a
  `{"group": id, "tasks": [...]}` step runs its tasks together (`optional` members,
  `min_completed`).
- Conditions: `reach` (`pos` and `radius`, or a box `mins` and `maxs`), `hold`, `flashlight`, `weapon_equipped`, `loadout_owned`,
  `shots_fired`, `projectile_spawned`, `gibs_created`, `launch_impact`, `entity_spawned`,
  `entity_moved`, `kills`, `entities_alive`, `deliver`, combined with `all`, `any`, `not`;
  `fail_if` fails a task.
- Each task can run console lines `on_start`, `on_complete`, `on_failed`, `on_timed_out` and
  `on_dropped`: `give`, `spawn_at`, `ent_fire`, `caption`, `exec`, or `objectives push` /
  `load` to chain the next plan.
- `start_mode`: `on_gameplay`, `after_profile_warmup` or `manual`. `on_finish`:
  `keep_open`, `finish_trace` or `auto_exit`. `session_deadline_s` and `trace_budget_mb` bound
  a capture.

**Manage a plan.**

| Command | Effect |
| --- | --- |
| `objectives load <path>` | Loads asynchronously. On success it replaces the current plan and progress. Reload to reset or apply edits. |
| `objectives push "<json>"` | Arms an inline plan; write its quotes as `'` (the console strips `"`). |
| `objectives start` | Starts any armed plan on the next live gameplay frame. Restarts a finished plan from the beginning. |
| `objectives pause` / `resume` | Holds and resumes task timers. Menus, the console, loading and death pause them by themselves. |
| `objectives skip [id]` | Closes every active task, or one task or group, as skipped. |
| `objectives previous` | Reopens the preceding step of the current sequence with fresh checks, returning to its map if needed. |
| `objectives stop` | Finishes the plan now and runs its `on_finish` action. |
| `objectives clear` | Drops the plan and its card. |
| `objectives status` | Lists every step and task with its state and progress. |

**Make a scenario.** Put a standalone `cfg/<name>.json` plan with `"map"` (on the root or any
sequential subgroup or task, disallowed inside `parallel` groups) and `"on_start"` setup
commands (`sv_cheats 1`, `setpos`/`setang`, `give`, `spawn_at`, `global_set`):
`objectives load cfg/<name>.json` loads each declared map and waits to unlock that node (and run
its `on_start`) until the map finishes loading, without cancelling the active session. Outcome
lines can also call script aliases or `player_weaponstrip` (`ent_create` + `ent_fire`). Fields,
conditions and the report format: [non-retail features](docs/non-retail-features.md)
"Debug objectives" and docs/DESIGN.md "Debug objectives".

### One request to an agent (`prompt`)

With `debug-tools`, `prompt <text>` in the developer console has an installed command line
agent carry the request out with console commands. It needs [Claude Code](https://claude.com/claude-code)
(`claude`) or [OpenCode](https://opencode.ai) (`opencode`), installed and signed in by you;
both are optional and nothing else uses them. `prompt_agent none` (the default) starts no program.
**Your text and a snapshot with a picture of the view go to the agent's provider**, at what your
plan charges. The agent can also edit the running map's extension files. Set it up with the `.agents/skills/hl2-prompt` skill; details: [non-retail features](docs/non-retail-features.md)
"One request to an agent". A `claude` request was answered on macOS; `opencode` with a model, and Windows, are **not tested**.

### Live AI debug session (`/hl2-session`)

HL2-RS ships an in-repo `/hl2-session` skill so you can talk to an AI coding assistant from the in-game developer console, run inspection commands, and rebuild-and-restart back to where you were.

- **Prerequisites**: a packaged build that includes the default `debug-tools` plugin (`.\scripts\build-bevy.ps1` on Windows, `./scripts/build-bevy.sh` on macOS/Linux) and Python 3 on `PATH` (standard library only, no third-party Python packages).
- **Start from your assistant**: open this repository in Claude Code (`.claude/skills/hl2-session/SKILL.md`), Codex, or Gemini (`.agents/skills/hl2-session/SKILL.md` — no symlinks required on Windows) and run `/hl2-session`.
- **Attach while playing**: invoke `/hl2-session` while the game is open. The skill reuses local RCON or asks the debug plugin to enable it without opening the console, stealing focus, or restarting. Older builds that support `agent_rcon` can still be enabled from the developer console. If several games are open, select one with `session.py attach --enable --pid PID`. On POSIX the helper checks socket ownership using `lsof` or Linux `ss`. On Windows it uses PowerShell and the `NetTCPIP` module.
- **Chat mode**: `/hl2-session` starts watching, then enables `chat_mode 2` just before its greeting on supported builds. Open the developer console, type a message after `say_context ` and press Enter; erase the `say_context ` to run a command. The assistant gets your message with a picture of the game without the console, your position and what is under the crosshair, so aim at what you mean before you open the console. `chat_mode 1` prefills `say ` for text alone. `chat_mode 3` prefills `prompt `. `chat_mode 0` turns the prefix off. `say <message>` sends the text alone, also on older builds. Ordinary launches default to 0.
  For example, `bind F7 "chat_mode 1; showconsole"` opens plain chat from gameplay and `bind F8 "chat_mode 2; showconsole"` opens snapshot chat. Both leave the line editable until Enter. An existing draft takes precedence.
- **Replies and restart**: the console shows the assistant's status and responses. Replies and status can also appear in the gameplay caption panel while the console is closed. If the skill launched the game through `session.py launch`, `restart.py` can build while you keep playing and relaunch at the same map, position and view with your authorization.
- **Security and platform notes**: `hl2-session` connects only over loopback. Skill-managed sessions use `127.0.0.1` and a per-session password. Late activation keeps credentials in the private per-process temp directory. Supervised startup supplies its password on the command line, where local process inspection can see it. Packaged attachment was tested headlessly on macOS. Windows and Linux runtime attachment are **not tested**.

For manual network administration, start the game with `-usercon`, `+ip` set
to the specific local interface address, `+hostport` set to the RCON port,
`--rcon-peer` set to the one allowed client's IP as seen by the game, and
`--rcon-password-file` pointing to a private file. Put a cryptographically
generated 48-character lowercase hexadecimal password in that file and keep it
in your user directory (`chmod 600` on Unix). A standard Source RCON client
can connect from the allowed address. This listener's credential stays separate
from `rcon_password` and the skill's discovery files. Restart to load a changed
password. Source RCON sends passwords and commands in plaintext, so use an
encrypted VPN for Internet access and bind to its interface. Only one RCON
listener runs per game, so use a local launch for `hl2-session`.

### Performance tracing (`/hl2-performance-trace`)

HL2-RS ships an in-repo `/hl2-performance-trace` skill so AI assistants and contributors can orchestrate repeatable CPU, allocation, system-resource, and GPU/display-pacing captures across live `/hl2-session` and headless runs:

- **Prerequisites**: Python 3 on `PATH` (standard library only). macOS Metal System Trace (`capture.py metal-record`) and CPU sampling (`capture.py sample-record`) additionally use Xcode `xcrun xctrace` and `sample` when installed.
- **Start from your assistant**: open this repository in Claude Code (`.claude/skills/hl2-performance-trace/SKILL.md`), Codex, or Gemini (`.agents/skills/hl2-performance-trace/SKILL.md`) and run `/hl2-performance-trace`.
- **Modes and workflow**: `scripts/capture.py` supports `stages` (`--profile` CPU stages on the everyday build), `pacing` (everyday build + `--profile` for uninflated Metal GPU and surface-pacing captures), `trace` (`trace-chrome` system/render/HL2-RS game/state spans), and `trace-alloc` (`state_frame` per-frame allocation counts/bytes). Live captures write into `artifacts/perf-traces/` through `/hl2-session` (`agent_resume` + `quit`, never `restart.py` during a trace run), `capture.py analyze --dir <dir> --delete-raw` writes summaries (`trace_summary.py`, `trace_waste.py`, `resource_sampler.py`, `metal_gpu.py`, `sample_summary.py`) and prunes multi-GB raw traces on success, and `capture.py restore` restores the everyday non-trace binary.
- **Platform notes**: cross-platform unit tests run in CI and a macOS headless `stages` capture + analysis smoke test ran against `bin/hl2-bevy`; live `trace-alloc`/Metal workflows are macOS-tested and Windows runtime tracing is **not tested** yet.
- **Long sessions**: for hours of play, such as a campaign walkthrough, use `perf_record <path> [budget_ms]` instead of `--profile` or a trace. It writes slow spots, per-map summaries and route waypoints as JSON lines, about 250 KB an hour, capped at 64 MB, with flat memory ([non-retail features](docs/non-retail-features.md#long-session-slow-spot-record-perf_record)). Keep Metal and chrome traces to short windows: 15 seconds of Metal trace is about 375 MB raw.

## Implemented so far

In short: owned VPK/BSP/VMT/VTF/MDL/PHY/audio readers; world, displacement, prop and model rendering with baked lightmaps, Source model lighting, HDR auto exposure, bloom, skies, directional sun layers, terrain decals and live monitors; fixed-step player movement and collision; entity I/O, doors, triggers and choreographed scenes with layered gestures, facial flexes and lip sync; the HL2 arsenal through the gravity gun, frag, crossbow, RPG and bug bait (crowbar, pistol, .357, SMG1, AR2, shotgun first) with their HUD; VPhysics-like props with breakables, gibs, explosive barrels (they ignite, burn with the installed burning_character particles and explode) and basic constraints; progressive `func_breakable_surf` glass with partial pane removal and glass flecks, `env_fire` fires with their heat model, spread, burn damage, `env_firesource` / `env_firesensor` and the installed fire particles; NPC AI ported from the SDK for metrocops, Combine soldiers (including shotgunner, elite and prison guard), citizens/rebels and the Barney/Alyx allies (senses, relationships, schedules, cover and reload, NPC weapons, grenades, kicks, speech and footsteps; few native comparisons), classic and poison zombies (chase, claws/bites, headcrab bodygroup, burning), squads (membership, shared enemies, squad speech), NPC death ragdolls from the models' .phy ragdolls (jointed bodies with authored limits; the player walks through them; shots, explosions and crossbow pins act on corpses; retired beyond eight by fading; death forces checked against native pistol/shotgun kills); friendly NPCs immune to the player (F4 debug option to allow it); runtime entity creation (F4 spawn overlay with NPC and physics-prop tabs, npc_create, ent_create, prop_physics_create, npc_template_maker copies); and map transitions. The full item-by-item list is in [docs/features.md](docs/features.md).

Brush dust volumes draw motes and clouds. Sprite glows sample solid brushes. Light glows and sunlight sample static and moving silhouettes with animated cutouts. Sunlight also checks miniature sky geometry. Sun and light glows fade over time and use the map’s HDR scale. Terrain blends use paired normals for reflections and flashlight lighting. Scene speech plays at the actor and nearby microphones relay it through their named speakers. Speaker filtering and glow visibility are approximations. See [controlled checks](docs/validation.md) for tested views and limits.

Loose batteries, first-aid kits, ammo and supported world weapons have model-based
physics. With cheats enabled, `ent_create item_battery`, `ent_create item_healthkit`,
`ent_create item_ammo_ar2` and `ent_create weapon_ar2` place them at the aim point.
The plaza prop scaling runner and its measurements are in [docs/performance.md](docs/performance.md#o44-loose-props-on-the-train-station-plaza-2026-11-25).

Companions can follow a player or named target and lead the player to a map
goal. A [controlled City 17 replay](docs/validation.md#companion-goals-2026-12-17)
covers Barney. Full formations, escort dialogue and ordinary campaign progression
remain unverified.

## Fidelity work remaining

This is not a completed rewrite of Source. [Retail differences](docs/retail-differences.md) lists what retail does that HL2-RS does not, by area, with content counts. Major gaps include squad strategy slots, AI gesture layers (move-and-shoot recoil, flinches), most other NPC classes and native-verified NPC navigation/combat, arsenal and prop-physics leftovers (STATUS "Deferred physics/arsenal leftovers": ropes, code-made fires (molotovs, extinguishers), ragdoll gibs, several native comparisons), recoil and muzzle-effect fidelity, exact prediction spread and shotgun pellet hull traces, drowning and the rest of the player damage pipeline (knockback, punch angles, time-based damage), vehicles, save/load, campaign state transfer, complete choreography movement/loops/subscenes/dialogue/lip sync, non-sound animation events/blends/layered gestures/IK/flexes, ragdoll fidelity (death animation velocity, prop_ragdoll map bodies, headcrab release, burning ragdolls), dynamic/animated PHY collision, moving-platform behavior and blocked-door handling. Scripted movement and parenting/attachments are incomplete. History/aux-power panels, zoom/convar gates and additional VGUI animation commands remain unfinished. Projectile collision/material response, relationship and damage filters, water rejection, guided targeting, dissolve visuals and explosion particles do not reproduce the full native behavior.

Water surfaces use animated normals, cubemap reflections and scene refraction. Players can swim along the bottom, climb low ledges, board floating props and use HEV power to breathe. The Canals 01 movement test covers a pallet, crate and boat. Mounted guns can be held by the player, by soldiers and by the map, and the APC and the cars that maps send along a path drive on their own wheels. The airboat of d1_canals_06 can be driven, supply crates, chargers, buttons and valve wheels work, and hunter-choppers fly, shoot and bomb (tests over the installed maps, a first look at boat and chopper; not compared with the retail game). Submerged camera leaves select water fog and authored Refract overlays. Reflection coverage, underwater motion parity and exact water audio still need work. Surface movement modifiers and prediction also need work. Player ladders follow the authored ladder lines, with mount and step sounds. Use-only ladder controls and their binding hint are available through `sv_ladder_useonly`. The renderer lacks Source's full lighting/material system: exact lighting brightness and reflection parity (bumped studio meshes use authored tangents where available, and viewmodel cubemap directions follow the camera), light probes, complete shadow parity, sky polygon masking, layered refraction, dynamic lightstyles and many material proxies. Symbolic speech now uses the owned actor-model gender registry and registered wave alternatives. Audio has Source distance gain for ambient_generic loops and env_soundscape backgrounds (SDK selection and 3 s crossfades, tested on d1_trainstation_02), player footsteps (SDK step timing and surface sounds) and surface-dependent impact sounds for bullets and the crowbar, but still lacks streaming, stereo panning, DSP room effects and other compressed formats. Player damage follows the SDK order (skill 2 scale, integer armor/health, trigger_hurt for the player and NPCs, fall damage) and is refused while the map's `gordon_invulnerable` env_global is on (d1_trainstation_01-03); env_global states carry across level changes. Damage shows the owned HudDamageIndicator sequences, DamageEffect/env_fade screen fades and, with the suit only, HEV voice sentences (VOX words from sentences.txt, HEV_DEAD at death); without the suit only Player.Death / Player.FallGib play. The player respawns by restarting the map; drowning damage recovers after surfacing. Saves are unfinished. Audio preparation runs on workers, with bounded content-verified sample reuse between maps. Content mounting follows each game's `gameinfo.txt` search path; arbitrary mod/engine search-path behavior remains unverified. Supported map loading does not prove that a map's gameplay works.

## Rebuild and inspect

With Rust stable, rustfmt, Clippy and Visual Studio C++ tooling installed, rebuild using:

```powershell
.\scripts\build-bevy.ps1
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
.\launch-bevy.cmd --movement-script test-inputs/bevy-movement.json --capture artifacts/check-movement.png --report artifacts/check-movement.json
```

A playtest walks a map the way a person does (rules and steps: docs/playtests.md). `--route` names the walk,
`--play-log` records the player and every character per tick, `--io-trace` the map's events, and
`--speed 4` runs the same ticks four times as fast:

```powershell
.\launch-bevy.cmd --map d1_trainstation_02 --route test-inputs/routes/d1_trainstation_02.json --play-log artifacts/play.jsonl --io-trace artifacts/io.txt --report artifacts/play.json --speed 4 --mute
```

`build-bevy.ps1` replaces the executable used by the launchers; changing source or committing it does not rebuild that executable. Use `-DebugBuild` only when deliberately packaging a debug build. `bin/build-bevy-info.json` records the packaged executable and shader fingerprints. Runtime captures/reports are written in ignored `artifacts/`.

## Research boundary

Native binary research happens outside this source checkout: private binary copies, databases, pseudocode, indices and research scripts are kept separately and are not part of this repository. They are a reference for implementing behavior; none of that native code is loaded or compiled into the Rust runtime. Native exports are approximate pseudocode, not recovered original source.

Advanced video options and developer tools are optional source-built plugins, on by default; see [plugins](docs/plugins.md). On macOS the packaged replay suite ran on the default build with both plugins, and core-only and single-plugin builds were launched by hand. Replays on those other selections, Windows at runtime and frame time before and after are **not tested**.

Development used the universal-modder Codex plugin and ten skills, version 0.2.0. They are not runtime or build dependencies. Its FAL capabilities are unused. The requested three reference repositories were read and are recorded in [research](docs/research.md). See [validation](docs/validation.md) for concrete checks and [MODLOG](MODLOG.md) for implementation notes.

This is an AI-assisted project developed with OpenAI Codex (GPT-6) and, since 2026-10-06, Anthropic Claude Code (Claude Opus 5.5), with original-game testing and manual review of selected native behavior. It remains an experimental reconstruction. Contributions are welcome; read [CONTRIBUTING](CONTRIBUTING.md) for the code boundaries, checks and useful evidence to include in a PR.

Original project code is MIT licensed. Installed assets and private analysis retain their own rights and are excluded from Git. Dependencies retain their own licenses.

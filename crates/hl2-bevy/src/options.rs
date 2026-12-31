//! Command-line options: parsing and validation.
use super::{Options, assets, audio, gameplay, startup};
use anyhow::{Context, Result, bail};
use bevy::prelude::Vec3;
use startup::{require_map_for, startup_display_mode};
use std::path::PathBuf;

impl Options {
    /// A movement script or a route plays, not a person.
    pub(super) fn scripted(&self) -> bool {
        self.movement_script.is_some() || self.route.is_some()
    }
    pub(super) fn parse(config: hl2_ui::config::Config) -> Result<Self> {
        let (options, installation) = Self::parse_from(std::env::args().skip(1), config)?;
        options.finish_startup(installation)
    }
    pub(super) fn parse_from(
        args: impl IntoIterator<Item = String>,
        config: hl2_ui::config::Config,
    ) -> Result<(Self, startup::InstallationRequest)> {
        let (args, startup_commands) = split_startup_commands(args);
        let mut args = args.into_iter();
        let mut cli = Cli::default();
        let mut options = Self::defaults(config);
        options.startup_commands = startup_commands;
        while let Some(arg) = args.next() {
            if let Some(name) = [
                "--position",
                "--yaw",
                "--pitch",
                "--fly",
                "--movement-script",
                "--capture-live",
                "--capture-burst",
                "--capture-monitor",
            ]
            .into_iter()
            .find(|name| *name == arg)
            {
                options.map_dependent.push(name);
            }
            Self::parse_flag(&mut options, &arg, &mut args, &mut cli)?;
        }
        Self::validated(options, cli)
    }

    fn defaults(config: hl2_ui::config::Config) -> Self {
        Self {
            game: PathBuf::new(),
            map: None,
            map_dependent: Vec::new(),
            frames: None,
            ticks: None,
            capture: None,
            capture_burst: 0,
            capture_every: None,
            capture_live: false,
            monitor_capture: None,
            report: "artifacts/bevy-report.json".into(),
            position: None,
            yaw: None,
            pitch: 0.,
            profile: false,
            uncapped: false,
            timescale: 1.,
            max_fps: None,
            cpu_skinning: false,
            no_pvs: false,
            world_partition: false,
            width: config.video.width,
            height: config.video.height,
            display_mode: config.video.display_mode,
            follows_window: config.video.frame_follows_window(),
            fly: false,
            movement_script: None,
            route: None,
            speed: 1.,
            play_log: None,
            volume: config.audio.volume,
            mute: false,
            audio_trace: None,
            io_trace: None,
            no_focus: false,
            background: false,
            capture_window: false,
            window_at: None,
            tonemap_scale: None,
            fake_monitor: None,
            main_menu: false,
            background_map: None,
            novid: false,
            condebug: false,
            usercon: false,
            rcon_peer: None,
            rcon_password_file: None,
            startup_commands: Vec::new(),
            script_npc_classes: std::collections::BTreeSet::new(),
            script_weapons: std::collections::BTreeSet::new(),
            script_npc_weapons: std::collections::BTreeSet::new(),
            world_extensions: Vec::new(),
            isolation: Default::default(),
            config,
        }
    }

    fn parse_flag(
        options: &mut Self,
        arg: &str,
        args: &mut dyn Iterator<Item = String>,
        cli: &mut Cli,
    ) -> Result<()> {
        let mut next = || -> Result<String> {
            args.next()
                .with_context(|| format!("missing value after {arg}"))
        };
        match arg {
            "--game" => cli.game = Some(PathBuf::from(next()?)),
            "--setup" => cli.show_setup = true,
            "--no-setup" => cli.no_setup = true,
            "--setup-preview" => cli.setup_preview = Some(PathBuf::from(next()?)),
            "--map" => options.map = Some(next()?),
            "--frames" | "--ticks" => options.end_after(arg, next()?.parse()?),
            "--capture" => options.capture = Some(next()?.into()),
            "--capture-burst" => options.capture_burst = next()?.parse()?,
            "--capture-every" => options.capture_every = Some(next()?.parse()?),
            "--capture-live" => options.capture_live = true,
            "--capture-monitor" => options.monitor_capture = Some(next()?.into()),
            "--report" => options.report = next()?.into(),
            "--position" => {
                options.position = Some(Vec3::new(
                    next()?.parse()?,
                    next()?.parse()?,
                    next()?.parse()?,
                ))
            }
            "--yaw" => options.yaw = Some(next()?.parse::<f32>()?.to_radians()),
            "--no-pvs" => options.no_pvs = true,
            "--world-partition" => options.world_partition = true,
            "--cpu-skinning" => options.cpu_skinning = true,
            "--uncapped" => options.uncapped = true,
            "--timescale" => options.timescale = next()?.parse()?,
            "--max-fps" => options.max_fps = Some(next()?.parse()?),
            "--profile" => options.profile = true,
            "--pitch" => options.pitch = next()?.parse::<f32>()?.to_radians(),
            "--width" => options.width = next()?.parse()?,
            "--height" => options.height = next()?.parse()?,
            "--borderless" => cli.explicit_mode = Some(hl2_ui::config::DisplayMode::NoBorder),
            "--windowed" => cli.explicit_mode = Some(hl2_ui::config::DisplayMode::Windowed),
            "--fullscreen" => cli.explicit_mode = Some(hl2_ui::config::DisplayMode::Fullscreen),
            "--fly" => options.fly = true,
            "--movement-script" => options.movement_script = Some(next()?.into()),
            "--route" => options.route = Some(next()?.into()),
            "--play-log" => options.play_log = Some(next()?.into()),
            "--speed" => options.speed = speed(&next()?)?,
            "--volume" => options.volume = next()?.parse()?,
            "--audio-trace" => options.audio_trace = Some(next()?.into()),
            "--io-trace" => options.io_trace = Some(next()?.into()),
            "--mute" => options.mute = true,
            "--mute-ambient" => {
                audio::MUTE_AMBIENT.store(true, std::sync::atomic::Ordering::Relaxed)
            }
            "--frag-swept-box" => {
                assets::FRAG_RIGID_BODY.store(false, std::sync::atomic::Ordering::Relaxed)
            }
            "--no-focus" => options.no_focus = true,
            "--background" => options.background = true,
            "--capture-window" => options.capture_window = true,
            "--window-at" => {
                let x = next()?.parse()?;
                let y = next()?.parse()?;
                options.window_at = Some((x, y));
            }
            // Runtime entity limit (Source: MAX_EDICT_BITS 11 = 2048, compiled in);
            // 0 = no limit.
            "--max-edicts" => hl2_simulation::ai::spawn::MAX_EDICTS
                .store(next()?.parse()?, std::sync::atomic::Ordering::Relaxed),
            // Step 14 AI think loop (default on like Source's ai_disabled 0; console ai_disable).
            "--ai" => gameplay::AI_ENABLED.store(true, std::sync::atomic::Ordering::Relaxed),
            "--no-ai" => gameplay::AI_ENABLED.store(false, std::sync::atomic::Ordering::Relaxed),
            "--tonemap-scale" => {
                let scale: f32 = next()?.parse()?;
                if !(scale.is_finite() && scale > 0.) {
                    bail!("--tonemap-scale must be positive");
                }
                options.tonemap_scale = Some(scale);
            }
            "--fake-monitor" => {
                let spec = next()?;
                options.fake_monitor = Some(
                    spec.parse()
                        .with_context(|| format!("--fake-monitor {spec}"))?,
                );
            }
            "--main-menu" => options.main_menu = true,
            "-novid" | "--novid" => options.novid = true,
            "-condebug" => options.condebug = true,
            "--background-map" => options.background_map = Some(next()?),
            "--help" | "-h" => {
                startup::print_help();
                std::process::exit(0);
            }
            _ if options.parse_rcon_flag(arg, args)?
                || options.isolation.parse_flag(arg, args)? => {}
            _ => bail!("unknown option {arg}; use --help"),
        }
        Ok(())
    }

    fn parse_rcon_flag(
        &mut self,
        flag: &str,
        args: &mut dyn Iterator<Item = String>,
    ) -> Result<bool> {
        let mut next = || {
            args.next()
                .with_context(|| format!("missing value after {flag}"))
        };
        match flag {
            "-usercon" => self.usercon = true,
            "--rcon-peer" => {
                self.rcon_peer = Some(next()?.parse().context("invalid RCON peer IP address")?)
            }
            "--rcon-password-file" => self.rcon_password_file = Some(next()?.into()),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn validated(mut options: Self, cli: Cli) -> Result<(Self, startup::InstallationRequest)> {
        let Cli {
            game,
            show_setup,
            no_setup,
            setup_preview,
            explicit_mode,
        } = cli;
        require_map_for(options.map.as_deref(), &options.map_dependent)?;
        if options.capture_burst > 0 && options.capture.is_none() {
            bail!("--capture-burst requires --capture");
        }
        if !(0. ..=1.).contains(&options.volume) {
            bail!("--volume must be between 0 and 1");
        }
        if !(320..=8192).contains(&options.width) || !(240..=8192).contains(&options.height) {
            bail!("window size is outside 320x240..8192x8192");
        }
        if options.frames.is_some_and(|n| !(30..=200_000).contains(&n))
            || options.ticks.is_some_and(|n| !(1..=200_000).contains(&n))
        {
            bail!("--frames must be between 30 and 200000, --ticks between 1 and 200000");
        }
        if !(1. ..=16.).contains(&options.timescale) {
            bail!("--timescale must be between 1 and 16");
        }
        if options.max_fps.is_some_and(|n| !(10..=1000).contains(&n)) {
            bail!("--max-fps must be between 10 and 1000");
        }
        if !options.position.is_none_or(|p| p.is_finite())
            || !options.pitch.is_finite()
            || !options.yaw.is_none_or(f32::is_finite)
        {
            bail!("camera coordinates and angles must be finite");
        }
        options.check_capture_paths()?;
        if (options.capture.is_some() || options.monitor_capture.is_some()) && !options.ends() {
            options.frames = Some(120);
        }
        let unattended =
            options.ends() || options.capture.is_some() || options.monitor_capture.is_some();
        options.display_mode =
            startup_display_mode(options.display_mode, explicit_mode, unattended);
        if (show_setup || setup_preview.is_some()) && no_setup {
            bail!("--setup and --no-setup cannot be used together");
        }
        if let Some(path) = &setup_preview {
            crate::setup::check_preview_path(path)?;
        }
        let installation = startup::InstallationRequest {
            explicit: game,
            force: show_setup || setup_preview.is_some(),
            noninteractive: no_setup || unattended || options.no_focus || options.background,
            preview: setup_preview,
        };
        Ok((options, installation))
    }
}

impl Options {
    fn check_capture_paths(&self) -> Result<()> {
        let absolute_png = |path: &PathBuf| -> Result<_> {
            if path
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("png"))
            {
                bail!("capture must be a .png path");
            }
            Ok(std::path::absolute(path)?)
        };
        let primary = self.capture.as_ref().map(absolute_png).transpose()?;
        let monitor = self
            .monitor_capture
            .as_ref()
            .map(absolute_png)
            .transpose()?;
        if primary.is_none() && monitor.is_none() {
            return Ok(());
        }
        let report = std::path::absolute(&self.report)?;
        if monitor
            .as_ref()
            .is_some_and(|p| crate::capture::conflicts(p, &report, None))
            || primary.as_ref().is_some_and(|p| {
                monitor
                    .iter()
                    .chain([&report])
                    .any(|other| crate::capture::conflicts(p, other, Some(self.capture_burst)))
            })
        {
            bail!("--capture, --capture-monitor and --report must use different paths");
        }
        Ok(())
    }

    fn end_after(&mut self, flag: &str, count: u64) {
        let limit = match flag {
            "--ticks" => &mut self.ticks,
            _ => &mut self.frames,
        };
        *limit = Some(count);
    }
    /// The run ends by itself.
    pub(crate) fn ends(&self) -> bool {
        self.frames.is_some() || self.ticks.is_some() || self.scripted()
    }
    /// The run's length in frames or world ticks is reached.
    pub(crate) fn reached(&self, frames: u64, ticks: u64) -> bool {
        self.frames.is_some_and(|limit| frames >= limit)
            || self.ticks.is_some_and(|limit| ticks >= limit)
    }
}

/// Installation and display-mode requests read from the command line.
#[derive(Default)]
struct Cli {
    game: Option<PathBuf>,
    show_setup: bool,
    no_setup: bool,
    setup_preview: Option<PathBuf>,
    explicit_mode: Option<hl2_ui::config::DisplayMode>,
}

/// `--speed`: how much faster than the clock a long run goes.
fn speed(text: &str) -> anyhow::Result<f32> {
    let speed = text.parse()?;
    if !(0.1..=16.).contains(&speed) {
        bail!("--speed must be between 0.1 and 16");
    }
    Ok(speed)
}

/// Splits Source's `+command arguments` out of the command line: a `+` word starts a console
/// command that takes the words up to the next one starting with `-` or `+`.
fn split_startup_commands(args: impl IntoIterator<Item = String>) -> (Vec<String>, Vec<String>) {
    let mut flags = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut in_command = false;
    for arg in args {
        if let Some(command) = arg.strip_prefix('+') {
            commands.push(command.to_owned());
            in_command = true;
        } else if arg.starts_with('-') {
            flags.push(arg);
            in_command = false;
        } else if let Some(command) = commands.last_mut().filter(|_| in_command) {
            command.push(' ');
            command.push_str(&console_word(&arg));
        } else {
            flags.push(arg);
        }
    }
    (flags, commands)
}

/// A command-line word as one console word: quoted when it has spaces or separators.
fn console_word(word: &str) -> String {
    // `//` would start a comment outside quotes.
    if word.is_empty() || word.contains([' ', ';', '"']) || word.contains("//") {
        format!("\"{}\"", word.replace('"', ""))
    } else {
        word.to_owned()
    }
}

#[cfg(test)]
mod startup_command_tests {
    use super::*;

    fn split(args: &[&str]) -> (Vec<String>, Vec<String>) {
        split_startup_commands(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn a_word_with_double_slashes_stays_one_console_word() {
        let (_, commands) = split(&["+echo", "maps//demo"]);
        assert_eq!(commands, ["echo \"maps//demo\""]);
        let tokens = source_ui::console::command::tokenize(&commands[0]).unwrap();
        assert_eq!(tokens, [vec!["echo", "maps//demo"]]);
    }

    #[test]
    fn plus_words_become_console_commands_until_the_next_flag() {
        let (flags, commands) = split(&[
            "--map",
            "d1_trainstation_01",
            "+rcon_password",
            "s3cret",
            "-usercon",
            "+say",
            "hello there",
            "+sv_rcon_log",
            "0",
        ]);
        assert_eq!(flags, ["--map", "d1_trainstation_01", "-usercon"]);
        assert_eq!(
            commands,
            [
                "rcon_password s3cret",
                "say \"hello there\"",
                "sv_rcon_log 0"
            ]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Options;

    #[test]
    fn generated_images_cannot_replace_the_monitor_or_report() {
        let parse = |destination: &str, path: &str| {
            let args = [
                "--map",
                "test",
                "--capture",
                "snap-a.png",
                "--capture-burst",
                "12",
                destination,
                path,
            ];
            Options::parse_from(args.into_iter().map(str::to_owned), Default::default()).map(|_| ())
        };
        for flag in ["--capture-monitor", "--report"] {
            for path in ["snap-a-1.png", "snap-a-12.png", "snap-a-installed.png"] {
                assert!(
                    parse(flag, path)
                        .unwrap_err()
                        .to_string()
                        .contains("different paths")
                );
            }
            for path in [
                "snap-a-0.png",
                "snap-a-01.png",
                "snap-a-13.png",
                "dir/snap-a-1.png",
            ] {
                parse(flag, path).unwrap();
            }
            assert_eq!(parse(flag, "SNAP-A-1.png").is_err(), cfg!(windows));
        }
    }

    #[test]
    fn only_a_primary_capture_can_schedule_extra_frames() {
        let parse = |tail: &str| {
            let args = [
                "--no-setup",
                "--map",
                "test",
                "--capture-monitor",
                "screen.png",
            ];
            let args = args
                .into_iter()
                .chain(tail.split_whitespace())
                .map(str::to_owned);
            Options::parse_from(args, Default::default()).map(|_| ())
        };
        assert_eq!(
            parse("--capture-burst 650").unwrap_err().to_string(),
            "--capture-burst requires --capture"
        );
        parse("--capture-burst 0").unwrap();
        parse("--capture-burst 650 --capture main.png").unwrap();
    }

    #[test]
    fn final_images_and_report_need_distinct_destinations() {
        let parse = |main: &str, monitor: &str, report: &str| {
            let args = [
                "--no-setup",
                "--map",
                "test",
                "--capture",
                main,
                "--capture-monitor",
                monitor,
                "--report",
                report,
            ];
            Options::parse_from(args.into_iter().map(str::to_owned), Default::default()).map(|_| ())
        };
        for result in [
            parse("same.png", "same.png", "report.json"),
            parse("same.png", "other.png", "same.png"),
            parse("other.png", "same.png", "same.png"),
        ] {
            assert!(result.unwrap_err().to_string().contains("different paths"));
        }
        let absolute = std::path::absolute("images/same.png").unwrap();
        let absolute = absolute.to_str().unwrap();
        assert!(parse(absolute, "images/same.png", "report.json").is_err());
        parse(absolute, "other/same.png", "same.png").unwrap();
    }

    #[test]
    fn a_run_ends_after_its_frames_or_its_ticks() {
        let parse = |list: &str| {
            let args = list.split_whitespace().map(str::to_owned);
            Options::parse_from(args, Default::default()).map(|(options, _)| options)
        };
        let ticks = parse("--no-setup --ticks 30").unwrap();
        assert!(ticks.ends() && !ticks.reached(100_000, 29) && ticks.reached(1, 30));
        let frames = parse("--no-setup --frames 30").unwrap();
        assert!(frames.ends() && !frames.reached(29, 100_000) && frames.reached(30, 0));
        assert!(!parse("--no-setup").unwrap().ends());
        assert!(parse("--no-setup --ticks 0").is_err());
    }
}

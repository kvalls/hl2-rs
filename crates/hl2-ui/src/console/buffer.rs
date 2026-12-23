//! Console command buffer, aliases, `wait` tick delays and `exec` hold/release ordering.

#[cfg(test)]
mod tests;

use super::effect::Effect;
use super::Console;
use source_ui::console::command;
use std::collections::VecDeque;

/// Maximum commands executed in a single frame before dropping remaining due work.
pub const MAX_COMMANDS_PER_FRAME: usize = 4096;

/// Maximum nested `exec` depth.
pub const MAX_EXEC_DEPTH: u8 = 32;

/// Maximum alias body length in bytes (matching Source's 1024-byte buffer).
pub(super) const MAX_ALIAS_VALUE_BYTES: usize = 1024;

/// Maximum alias name length in bytes (exclusive: names of 32 or more bytes are rejected).
pub(super) const MAX_ALIAS_NAME_LEN: usize = 31;

/// Result of an off-thread `exec` file read delivered back to [`Console::complete_exec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecRead {
    Ok(String),
    Missing,
    TooLarge,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Alias {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Queued {
    tick: u64,
    tokens: Vec<String>,
    exec_depth: u8,
    /// Submitted by the remote console: it runs as remote whenever it comes due.
    remote: bool,
    /// The player typed it or pressed its key; `wait` and aliases keep this, `exec` drops it.
    player: bool,
}

/// An `exec` read in flight and the caller's commands it holds back until the file has run.
#[derive(Debug)]
struct Held {
    request: String,
    path: String,
    depth: u8,
    remote: bool,
    stash: Vec<Queued>,
}

#[derive(Debug, Default)]
pub(super) struct CommandBuffer {
    aliases: Vec<Alias>,
    queue: VecDeque<Queued>,
    tick: u64,
    ran_this_frame: usize,
    pub(super) exec_depth: u8,
    /// The running command came from the remote console.
    remote: bool,
    /// The running command, or the line being submitted, is the player's own.
    player: bool,
    held_exec: Option<Held>,
}

impl CommandBuffer {
    pub(super) fn aliases(&self) -> &[Alias] {
        &self.aliases
    }

    pub(super) fn find_alias(&self, name: &str) -> Option<&str> {
        self.aliases
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
            .map(|a| a.value.as_str())
    }

    /// Inserts or updates an alias; new aliases go to the front (newest first).
    pub(super) fn set_alias(&mut self, name: String, value: String) {
        if let Some(existing) = self
            .aliases
            .iter_mut()
            .find(|a| a.name.eq_ignore_ascii_case(&name))
        {
            existing.value = value;
        } else {
            self.aliases.insert(0, Alias { name, value });
        }
    }

    /// One frame. Command time stands still while an `exec` read is held, so a `wait` after
    /// the `exec` counts from when the file ran, whatever the read took.
    pub(super) fn advance_tick(&mut self) {
        if self.held_exec.is_none() {
            self.tick = self.tick.saturating_add(1);
        }
        self.ran_this_frame = 0;
    }

    /// Starts holding back the commands due now (the rest of the caller's text): they run after
    /// the file. Commands submitted while the read is in flight run as usual.
    pub(super) fn begin_exec(&mut self, request: String, path: String) {
        let stash = self.take_due();
        self.held_exec = Some(Held {
            request,
            path,
            depth: self.exec_depth.saturating_add(1),
            remote: self.remote,
            stash,
        });
    }

    /// An `exec` while another read is in flight queues behind it with the commands after it.
    /// Returns false when no read is in flight.
    pub(super) fn defer_exec(&mut self, tokens: Vec<String>) -> bool {
        let due = self.take_due();
        let (tick, exec_depth, remote) = (self.tick, self.exec_depth, self.remote);
        let player = self.player;
        let Some(held) = self.held_exec.as_mut() else {
            return false;
        };
        held.stash.push(Queued {
            tick,
            tokens,
            exec_depth,
            remote,
            player,
        });
        held.stash.extend(due);
        true
    }

    pub(super) fn exec_in_flight(&self) -> bool {
        self.held_exec.is_some()
    }

    fn take_due(&mut self) -> Vec<Queued> {
        let mut due = Vec::new();
        while self.queue.front().is_some_and(|q| q.tick <= self.tick) {
            due.extend(self.queue.pop_front());
        }
        due
    }

    pub(super) fn push_submission(
        &mut self,
        commands: Vec<Vec<String>>,
        front: bool,
        exec_depth: u8,
        remote: bool,
    ) {
        let mut due_now = Vec::new();
        let mut later = Vec::new();
        let origin = (exec_depth, remote, self.player && !remote);
        self.collect_line(commands, origin, &mut due_now, &mut later);
        self.insert_batch(due_now, later, front);
    }

    pub(super) fn push_exec_lines(
        &mut self,
        lines: Vec<Vec<Vec<String>>>,
        child_depth: u8,
        remote: bool,
    ) {
        let mut due_now = Vec::new();
        let mut later = Vec::new();
        for commands in lines {
            let origin = (child_depth, remote, false);
            self.collect_line(commands, origin, &mut due_now, &mut later);
        }
        later.sort_by_key(|item| item.tick);
        self.insert_batch(due_now, later, true);
    }

    fn collect_line(
        &self,
        commands: Vec<Vec<String>>,
        (exec_depth, remote, player): (u8, bool, bool),
        due_now: &mut Vec<Queued>,
        later: &mut Vec<Queued>,
    ) {
        let mut delay = 0u64;
        for tokens in commands {
            if tokens.is_empty() {
                continue;
            }
            if tokens[0].eq_ignore_ascii_case("wait") {
                delay = delay.saturating_add(wait_ticks(tokens.get(1).map(String::as_str)));
                continue;
            }
            let item = Queued {
                tick: self.tick.saturating_add(delay),
                tokens,
                exec_depth,
                remote,
                player,
            };
            if delay == 0 {
                due_now.push(item);
            } else {
                later.push(item);
            }
        }
    }

    fn insert_batch(&mut self, due_now: Vec<Queued>, later: Vec<Queued>, front: bool) {
        if front {
            for item in due_now.into_iter().rev() {
                self.queue.push_front(item);
            }
        } else {
            let pos = self
                .queue
                .iter()
                .position(|q| q.tick > self.tick)
                .unwrap_or(self.queue.len());
            for (offset, item) in due_now.into_iter().enumerate() {
                self.queue.insert(pos + offset, item);
            }
        }
        let mut iter = later.into_iter().peekable();
        while let Some(first) = iter.next() {
            let target = first.tick;
            let pos = self
                .queue
                .iter()
                // Source SDK CCommandBuffer: delayed work goes after everything already due at
                // its tick; only work due now jumps the queue.
                .position(|q| q.tick > target)
                .unwrap_or(self.queue.len());
            self.queue.insert(pos, first);
            let mut offset = 1;
            while iter.peek().is_some_and(|next| next.tick == target) {
                let next = iter.next().expect("peeked");
                self.queue.insert(pos + offset, next);
                offset += 1;
            }
        }
    }

    fn next_due(&mut self) -> Option<Queued> {
        let front = self.queue.front()?;
        if front.tick > self.tick {
            return None;
        }
        self.queue.pop_front()
    }

    fn drop_due(&mut self) {
        while self.queue.front().is_some_and(|q| q.tick <= self.tick) {
            self.queue.pop_front();
        }
    }
}

fn wait_ticks(arg: Option<&str>) -> u64 {
    match arg {
        None => 1,
        Some(value) => value.parse::<i64>().ok().filter(|&n| n > 0).unwrap_or(0) as u64,
    }
}

fn silent_missing(request: &str) -> bool {
    let bare = request
        .strip_suffix(".cfg")
        .or_else(|| request.strip_suffix(".CFG"))
        .unwrap_or(request);
    bare.eq_ignore_ascii_case("autoexec")
        || bare.eq_ignore_ascii_case("joystick")
        || bare.eq_ignore_ascii_case("game")
}

impl Console {
    /// The running command was typed at the local console or bound to a key the player
    /// pressed, not sent by a script, a startup line, map logic or the remote console.
    pub fn from_player(&self) -> bool {
        self.buffer.player && !self.remote.from_rcon
    }

    /// Whether the player defined an alias of this name, which would run in place of a command.
    pub fn has_alias(&self, name: &str) -> bool {
        self.buffer.find_alias(name).is_some()
    }

    /// Runs a line as the player's own ([`Self::from_player`]): a key they bound.
    pub fn execute_player(&mut self, line: &str) -> Vec<Effect> {
        self.as_player(|console| console.execute(line))
    }

    pub(super) fn as_player<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.buffer.player, true);
        let result = run(self);
        self.buffer.player = outer;
        result
    }

    /// Delivers the result of a pending `exec` file read and resumes queued commands.
    pub fn complete_exec(&mut self, result: ExecRead) -> Vec<Effect> {
        let Some(Held {
            request,
            path,
            depth: child_depth,
            remote,
            stash,
        }) = self.buffer.held_exec.take()
        else {
            return Vec::new();
        };
        // The held commands follow the file's lines.
        for item in stash.into_iter().rev() {
            self.buffer.queue.push_front(item);
        }
        match result {
            ExecRead::Ok(text) => {
                let mut parsed_lines = Vec::new();
                for line in command::script_lines(&text) {
                    // A line break ends a command even inside quotes, so an unclosed quote
                    // closes at the end of its line.
                    let parsed = command::tokenize(line)
                        .or_else(|_| command::tokenize(&format!("{line}\"")));
                    match parsed {
                        Ok(cmds) if !cmds.is_empty() => parsed_lines.push(cmds),
                        Ok(_) => {}
                        Err(err) => self.log(err),
                    }
                }
                self.buffer
                    .push_exec_lines(parsed_lines, child_depth, remote);
            }
            ExecRead::Missing => {
                if !silent_missing(&request) {
                    self.log(format!("'{request}' not present; not executing."));
                }
            }
            ExecRead::TooLarge => {
                self.log(format!("exec {path}: file size larger than 1 MB!"));
            }
            ExecRead::Error(err) => {
                self.log(format!("exec {path}: {err}"));
            }
        }
        self.drain_command_buffer()
    }

    /// Runs the due commands, each with the origin it was submitted from: a command the remote
    /// console delayed still prints and speaks as remote.
    pub(super) fn drain_command_buffer(&mut self) -> Vec<Effect> {
        let outer = self.remote.from_rcon;
        let mut effects = Vec::new();
        while let Some(item) = self.buffer.next_due() {
            if self.buffer.ran_this_frame >= MAX_COMMANDS_PER_FRAME {
                self.buffer.queue.push_front(item);
                self.buffer.drop_due();
                self.log(
                    "Command buffer limit exceeded; dropping remaining commands for this frame.",
                );
                break;
            }
            self.buffer.ran_this_frame += 1;
            self.buffer.exec_depth = item.exec_depth;
            self.buffer.remote = item.remote;
            self.buffer.player = item.player;
            self.remote.from_rcon = item.remote;
            if let Some(body) = self.buffer.find_alias(&item.tokens[0]).map(str::to_owned) {
                match command::tokenize(&body) {
                    Ok(commands) => {
                        self.buffer
                            .push_submission(commands, true, item.exec_depth, item.remote)
                    }
                    Err(err) => self.log(err),
                }
                continue;
            }
            match self.interpret(&item.tokens) {
                // Outside the remote request that queued it, the effect keeps its origin.
                Ok(Some(effect)) if item.remote && !outer => {
                    effects.push(Effect::Remote(Box::new(effect)))
                }
                Ok(Some(effect)) => effects.push(effect),
                Ok(None) => (),
                Err(error) => self.log(error),
            }
        }
        self.buffer.exec_depth = 0;
        self.buffer.remote = false;
        self.buffer.player = false;
        self.remote.from_rcon = outer;
        if !outer {
            // A delayed remote command's live snapshot has no remote reply to go to.
            self.flush_remote_snapshot();
        }
        effects
    }
}

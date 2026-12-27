//! How each agent is started for one request and how its answer is read. Both get one MCP
//! server, the game's own, and nothing else: no file, shell or web tools.
use super::Agent;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The MCP server's name, which starts the tool names the agents see.
pub const SERVER: &str = "hl2";

/// What one run needs.
pub struct Run<'a> {
    pub url: &'a str,
    pub token: &'a str,
    /// The fixed instruction and the commands of this game.
    pub instruction: &'a str,
    /// The player's words and what they were looking at.
    pub message: &'a str,
}

pub struct Launch {
    pub args: Vec<OsString>,
    pub env: Vec<(&'static str, String)>,
    /// Files to write before the start, readable by the player alone (one holds the token),
    /// and to remove after.
    pub files: Vec<(PathBuf, String)>,
}

fn bearer(token: &str) -> serde_json::Value {
    serde_json::json!({ "Authorization": format!("Bearer {token}") })
}

/// The command line for `agent`, whose working folder is `folder`. The request is one argument.
pub fn launch(agent: Agent, run: &Run<'_>, folder: &Path) -> Option<Launch> {
    match agent {
        Agent::None => None,
        Agent::Claude => Some(claude(run, folder)),
        Agent::Opencode => Some(opencode(run)),
    }
}

fn claude(run: &Run<'_>, folder: &Path) -> Launch {
    let path = folder.join("mcp.json");
    let server = serde_json::json!({
        "type": "http", "url": run.url, "headers": bearer(run.token)
    });
    let config = serde_json::json!({ "mcpServers": { SERVER: server } }).to_string();
    let mut args: Vec<OsString> = [
        "-p",
        "--output-format",
        "json",
        // No built-in tools at all, and no server but ours.
        "--tools",
        "",
        "--strict-mcp-config",
        "--allowedTools",
        "mcp__hl2__console,mcp__hl2__look,mcp__hl2__files,mcp__hl2__read_file,mcp__hl2__edit_file",
        "--permission-mode",
        "dontAsk",
        "--no-session-persistence",
        "--setting-sources",
        "",
        "--disable-slash-commands",
        "--system-prompt-file",
    ]
    .map(OsString::from)
    .into();
    // In a file: with the request it would pass Windows' limit on a command line.
    let system = folder.join("instruction.md");
    args.push(system.clone().into());
    args.push("--mcp-config".into());
    args.push(path.clone().into());
    // Variadic options end here: the request is an argument however it starts.
    args.push("--".into());
    args.push(run.message.into());
    Launch {
        args,
        env: Vec::new(),
        files: vec![(path, config), (system, run.instruction.to_owned())],
    }
}

fn opencode(run: &Run<'_>) -> Launch {
    let permission = serde_json::json!({
        "*": "deny", "hl2_console": "allow", "hl2_look": "allow",
        "hl2_files": "allow", "hl2_read_file": "allow", "hl2_edit_file": "allow"
    });
    let config = serde_json::json!({
        "mcp": { SERVER: {
            "type": "remote", "url": run.url, "enabled": true, "oauth": false,
            "headers": bearer(run.token)
        } },
        "permission": permission,
        "agent": { SERVER: { "mode": "primary", "prompt": run.instruction, "permission": permission } }
    });
    let args = [
        "run", "--format", "json", "--pure", "--agent", SERVER, "--title", SERVER, "--",
    ];
    let mut args: Vec<OsString> = args.map(OsString::from).into();
    args.push(run.message.into());
    Launch {
        args,
        env: vec![("OPENCODE_CONFIG_CONTENT", config.to_string())],
        files: Vec::new(),
    }
}

/// The agent's last answer in what it printed, or why there is none.
pub fn answer(agent: Agent, output: &str) -> Result<String, String> {
    let lines = output
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok());
    let mut text = None;
    let mut error = None;
    for value in lines {
        match agent {
            Agent::Claude => {
                if let Some(result) = value["result"].as_str() {
                    let failed = value["is_error"].as_bool() == Some(true);
                    *(if failed { &mut error } else { &mut text }) = Some(result.to_owned());
                }
            }
            _ => {
                if value["type"] == "text"
                    && let Some(part) = value["part"]["text"].as_str()
                {
                    text = Some(part.to_owned());
                }
                if value["type"] == "error" {
                    error = Some(value["error"].to_string());
                }
            }
        }
    }
    match (text, error) {
        (_, Some(error)) => Err(error),
        (Some(text), None) => Ok(text),
        (None, None) => Err("no answer".into()),
    }
}

/// The program of `agent`: on the search path, else where its installer puts it.
pub fn program(agent: Agent, path: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let file = format!("{}{}", agent.name(), std::env::consts::EXE_SUFFIX);
    let mut folders: Vec<PathBuf> = path
        .as_deref()
        .map(|path| std::env::split_paths(path).collect())
        .unwrap_or_default();
    if let Some(home) = home.map(PathBuf::from) {
        folders.push(home.join(".local/bin"));
        folders.push(home.join(".opencode/bin"));
    }
    folders
        .iter()
        .map(|folder| folder.join(&file))
        .find(|p| p.is_file())
}

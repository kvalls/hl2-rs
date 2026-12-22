//! Console script commands: `alias`, `exec` and `wait`.

use super::{Outcome, Spec};
use crate::console::buffer::{MAX_ALIAS_NAME_LEN, MAX_ALIAS_VALUE_BYTES, MAX_EXEC_DEPTH};
use crate::console::{Console, Effect};

const BLOCKED_EXTENSIONS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "com", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msc", "scr",
    "pif", "msi", "sh", "dylib", "so", "app", "zip", "rar", "7z", "tar", "gz", "vpk", "bsp", "pak",
];

fn truncate_bytes(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

pub(super) fn alias(console: &mut Console, _spec: &Spec, args: &[String]) -> Outcome {
    if args.is_empty() {
        console.log("Current alias commands:");
        let lines: Vec<String> = console
            .buffer
            .aliases()
            .iter()
            .map(|a| format!("{} : {}", a.name, a.value))
            .collect();
        for line in lines {
            console.log(line);
        }
        return Ok(None);
    }
    let name = &args[0];
    if name.len() > MAX_ALIAS_NAME_LEN {
        console.log("Alias name is too long");
        return Ok(None);
    }
    if name.eq_ignore_ascii_case("dsp_player") || name.eq_ignore_ascii_case("room_type") {
        console.log(format!("Can't alias {name}"));
        return Ok(None);
    }
    let value = truncate_bytes(&args[1..].join(" "), MAX_ALIAS_VALUE_BYTES);
    console.buffer.set_alias(name.clone(), value);
    Ok(None)
}

fn normalize_exec_path(raw: &str) -> Result<String, String> {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains('\\')
        || raw.contains(':')
        || raw.contains("..")
        || raw.contains(['\n', '\r', '\0'])
    {
        return Err(format!("exec {raw}: invalid path."));
    }
    let last_segment = raw.rsplit('/').next().unwrap_or(raw);
    let with_ext = if last_segment.contains('.') {
        format!("cfg/{raw}")
    } else {
        format!("cfg/{raw}.cfg")
    };
    let ext = with_ext
        .rsplit('/')
        .next()
        .and_then(|file| file.rsplit_once('.'))
        .map(|(_, ext)| ext);
    if ext.is_some_and(|e| BLOCKED_EXTENSIONS.iter().any(|b| b.eq_ignore_ascii_case(e))) {
        return Err(format!("exec {with_ext}: invalid file type."));
    }
    Ok(with_ext)
}

pub(super) fn exec(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    // Path IDs (retail's optional second argument) are not supported: refusing one beats running
    // a file from a search path the caller did not ask for.
    let [raw] = args else {
        return Err(spec.usage());
    };
    if console.buffer.exec_in_flight() {
        let tokens = std::iter::once("exec".to_owned()).chain(args.iter().cloned());
        console.buffer.defer_exec(tokens.collect());
        return Ok(None);
    }
    let path = match normalize_exec_path(raw) {
        Ok(path) => path,
        Err(msg) => {
            console.log(msg);
            return Ok(None);
        }
    };
    if console.buffer.exec_depth >= MAX_EXEC_DEPTH {
        console.log("exec: maximum nesting depth (32) exceeded.");
        return Ok(None);
    }
    console.buffer.begin_exec(raw.clone(), path.clone());
    Ok(Some(Effect::Exec {
        request: raw.clone(),
        path,
    }))
}

pub(super) fn wait(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.len() > 1 {
        return Err(spec.usage());
    }
    Ok(None)
}

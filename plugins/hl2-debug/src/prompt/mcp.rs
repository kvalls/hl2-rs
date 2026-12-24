//! The agent's one door into the game: a Model Context Protocol server over HTTP on loopback,
//! for one request and behind its own token. Its tools are `console` (run a command, read its
//! answer), `look` (new pictures of the player's view), and `files`, `read_file` and
//! `edit_file` for the text files the game's contributors offer.
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The largest request body taken.
const BODY_LIMIT: usize = 64 * 1024;
const PROTOCOL: &str = "2025-03-26";

/// What the game does for the two tools; calls come from the server's threads.
pub trait Tools: Send + Sync + 'static {
    /// Runs one console line and returns its answer; `Err` is told to the agent as an error.
    fn console(&self, command: &str) -> Result<String, String>;
    /// PNG pictures: of the player's view, or of a drone's (its name and the quality).
    fn look(&self, drone: Option<(&str, &str)>) -> Result<Vec<Vec<u8>>, String>;
    /// The names of the files on offer.
    fn files(&self) -> Result<String, String>;
    fn read_file(&self, name: &str) -> Result<String, String>;
    fn edit_file(&self, name: &str, old: &str, new: &str) -> Result<String, String>;
}

/// Listens until dropped.
pub struct Server {
    pub url: String,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn start(token: String, tools: Arc<dyn Tools>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}/mcp", listener.local_addr()?);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let token: Arc<str> = token.into();
        std::thread::Builder::new()
            .name("hl2-prompt-listener".into())
            .spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    let Ok((stream, _)) = listener.accept() else {
                        std::thread::sleep(Duration::from_millis(20));
                        continue;
                    };
                    let (tools, token) = (tools.clone(), token.clone());
                    let stopped = stopped.clone();
                    std::thread::spawn(move || {
                        let _ = serve(stream, &token, tools.as_ref(), &stopped);
                    });
                }
            })?;
        Ok(Self { url, stop })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn serve(stream: TcpStream, token: &str, tools: &dyn Tools, stop: &AtomicBool) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(150)))?;
    let mut output = stream.try_clone()?;
    let mut input = io::BufReader::new(stream);
    while !stop.load(Ordering::Relaxed) {
        let Some(request) = read(&mut input)? else {
            break;
        };
        let (status, body) = respond(&request, token, tools);
        write!(
            output,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        output.flush()?;
    }
    Ok(())
}

struct Request {
    method: String,
    authorization: String,
    body: Vec<u8>,
}

fn read(input: &mut impl BufRead) -> io::Result<Option<Request>> {
    let mut line = String::new();
    // Headers are short: a longer one is not ours.
    let mut header = |input: &mut dyn BufRead| -> io::Result<String> {
        line.clear();
        Read::take(input, 8192).read_line(&mut line)?;
        Ok(line.trim_end().to_owned())
    };
    let first = header(input)?;
    let Some(method) = first.split_whitespace().next().map(str::to_owned) else {
        return Ok(None);
    };
    let (mut authorization, mut length) = (String::new(), 0);
    for _ in 0..64 {
        let field = header(input)?;
        if field.is_empty() {
            if length > BODY_LIMIT {
                return Ok(None);
            }
            let mut body = vec![0; length];
            input.read_exact(&mut body)?;
            return Ok(Some(Request {
                method,
                authorization,
                body,
            }));
        }
        if let Some((name, value)) = field.split_once(':') {
            if name.eq_ignore_ascii_case("authorization") {
                authorization = value.trim().to_owned();
            } else if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(usize::MAX);
            }
        }
    }
    Ok(None)
}

/// The HTTP status and body answering `request`.
fn respond(request: &Request, token: &str, tools: &dyn Tools) -> (&'static str, String) {
    if request.authorization != format!("Bearer {token}") {
        return ("401 Unauthorized", String::new());
    }
    if request.method != "POST" {
        return ("405 Method Not Allowed", String::new());
    }
    let Ok(message) = serde_json::from_slice::<Value>(&request.body) else {
        return ("400 Bad Request", String::new());
    };
    // A notification wants no answer.
    let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
        return ("202 Accepted", String::new());
    };
    let reply = match result(&message, tools) {
        Some(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        None => json!({"jsonrpc": "2.0", "id": id,
            "error": {"code": -32601, "message": "unknown method"}}),
    };
    ("200 OK", reply.to_string())
}

fn result(message: &Value, tools: &dyn Tools) -> Option<Value> {
    let params = &message["params"];
    Some(match message["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": super::launch::SERVER, "version": "1"}
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": [
            {
                "name": "console",
                "description": "Run one HL2-RS console line in the running game and get what it printed.",
                "inputSchema": {"type": "object", "required": ["command"],
                    "properties": {"command": {"type": "string"}}}
            },
            {
                "name": "look",
                "description": "New pictures as the game is now, as after a change you made: of the player's view, or of what your drone sees. A drone's low picture shows layout and is cheap; full shows light and textures.",
                "inputSchema": {"type": "object", "properties": {
                    "drone": {"type": "string", "description": "A drone's name; without it, the player's view."},
                    "quality": {"type": "string", "enum": ["low", "full"]}}}
            },
            {
                "name": "files",
                "description": "The names of the files you may read; all but console.log may be edited.",
                "inputSchema": {"type": "object", "properties": {}}
            },
            {
                "name": "read_file",
                "description": "The text of one of those files.",
                "inputSchema": {"type": "object", "required": ["name"],
                    "properties": {"name": {"type": "string"}}}
            },
            {
                "name": "edit_file",
                "description": "Replace the one place old_text stands in a file with new_text. An empty old_text starts a listed file that is not there yet.",
                "inputSchema": {"type": "object", "required": ["name", "old_text", "new_text"],
                    "properties": {"name": {"type": "string"}, "old_text": {"type": "string"},
                        "new_text": {"type": "string"}}}
            }
        ]}),
        "tools/call" => call(params, tools),
        _ => return None,
    })
}

fn call(params: &Value, tools: &dyn Tools) -> Value {
    let text = |text: String| json!([{"type": "text", "text": text}]);
    let argument = |name: &str| params["arguments"][name].as_str().unwrap_or_default();
    let answer = |done: Result<String, String>| match done {
        Ok(answer) => json!({"content": text(answer), "isError": false}),
        Err(error) => json!({"content": text(error), "isError": true}),
    };
    match params["name"].as_str() {
        Some("console") => answer(tools.console(argument("command"))),
        Some("files") => answer(tools.files()),
        Some("read_file") => answer(tools.read_file(argument("name"))),
        Some("edit_file") => {
            let (old, new) = (argument("old_text"), argument("new_text"));
            answer(tools.edit_file(argument("name"), old, new))
        }
        Some("look") => {
            let quality = Some(argument("quality")).filter(|q| !q.is_empty());
            let drone = Some(argument("drone")).filter(|name| !name.is_empty());
            pictures(tools.look(drone.map(|name| (name, quality.unwrap_or("low")))))
        }
        _ => json!({"content": text("Unknown tool.".into()), "isError": true}),
    }
}

fn pictures(found: Result<Vec<Vec<u8>>, String>) -> Value {
    let error = match found {
        Ok(found) if !found.is_empty() => {
            let content = found
                .iter()
                .map(|png| json!({"type": "image", "mimeType": "image/png", "data": base64(png)}));
            return json!({"content": content.collect::<Vec<_>>(), "isError": false});
        }
        Ok(_) => "There is no picture.".to_owned(),
        Err(error) => error,
    };
    json!({"content": [{"type": "text", "text": error}], "isError": true})
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut word = [0; 4];
        word[1..=chunk.len()].copy_from_slice(chunk);
        let word = u32::from_be_bytes(word);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(DIGITS[(word >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Server, Tools, base64};
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;

    struct Fake;

    impl Tools for Fake {
        fn console(&self, command: &str) -> Result<String, String> {
            (command != "quit")
                .then(|| format!("ran {command}"))
                .ok_or_else(|| "Refused".into())
        }

        fn look(&self, drone: Option<(&str, &str)>) -> Result<Vec<Vec<u8>>, String> {
            match drone {
                None => Ok(vec![b"ab".to_vec()]),
                Some(("claude", "low")) => Ok(vec![b"abc".to_vec()]),
                Some((name, quality)) => Err(format!("no {quality} picture of {name}")),
            }
        }

        fn files(&self) -> Result<String, String> {
            Ok("m_ext".into())
        }

        fn read_file(&self, name: &str) -> Result<String, String> {
            Ok(format!("text of {name}"))
        }

        fn edit_file(&self, name: &str, old: &str, new: &str) -> Result<String, String> {
            Ok(format!("{name}: {old} to {new}"))
        }
    }

    fn post(url: &str, token: &str, body: &str) -> String {
        let address = url
            .strip_prefix("http://")
            .unwrap()
            .strip_suffix("/mcp")
            .unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        write!(
            stream,
            "POST /mcp HTTP/1.1\r\nauthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    }

    #[test]
    fn the_server_runs_commands_only_with_its_token() {
        let server = Server::start("secret".into(), Arc::new(Fake)).unwrap();
        let call = |command: &str| {
            format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"console","arguments":{{"command":"{command}"}}}}}}"#
            )
        };
        let reply = post(&server.url, "secret", &call("echo hi"));
        assert!(
            reply.contains("ran echo hi") && reply.contains(r#""isError":false"#),
            "{reply}"
        );
        let refused = post(&server.url, "secret", &call("quit"));
        assert!(refused.contains(r#""isError":true"#), "{refused}");
        let edit = post(
            &server.url,
            "secret",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"edit_file","arguments":{"name":"m_ext","old_text":"a;\"b","new_text":"c\n// d"}}}"#,
        );
        assert!(edit.contains(r#"m_ext: a;\"b to c\n// d"#), "{edit}");
        let look = |arguments: &str| {
            let body = format!(
                r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"look","arguments":{arguments}}}}}"#
            );
            post(&server.url, "secret", &body)
        };
        assert!(look("{}").contains(r#""data":"YWI=""#));
        assert!(look(r#"{"drone":"claude"}"#).contains(r#""data":"YWJj""#));
        let absent = look(r#"{"drone":"agy","quality":"full"}"#);
        assert!(absent.contains("no full picture of agy"), "{absent}");
        let wrong = post(&server.url, "guess", &call("echo hi"));
        assert!(
            wrong.starts_with("HTTP/1.1 401") && !wrong.contains("ran"),
            "{wrong}"
        );
        let init = post(
            &server.url,
            "secret",
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        );
        assert!(init.contains("2025-06-18"), "{init}");
        let note = post(
            &server.url,
            "secret",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        assert!(note.starts_with("HTTP/1.1 202"), "{note}");
    }

    #[test]
    fn pictures_go_as_base64() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"a", "YQ=="),
            (b"ab", "YWI="),
            (b"abc", "YWJj"),
        ] {
            assert_eq!(base64(bytes), text);
        }
    }
}

//! The plugin's data files: `.json` or `.jsonc`, both read the same way, with `//` and `/* */`
//! comments and a comma after the last item allowed. A file is known by its name without the
//! extension.

use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 2] = ["jsonc", "json"];

/// A data file's name in lower case without its extension; `None` for any other file.
pub(crate) fn stem(path: &Path) -> Option<String> {
    let extension = path.extension()?;
    let ours = EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e));
    ours.then(|| path.file_stem().unwrap_or_default().to_string_lossy())
        .map(|name| name.to_ascii_lowercase())
}

/// The data file of that name in `folder`, whichever extension it has; `.json` for a new one.
pub(crate) fn file(folder: &Path, stem: &str) -> PathBuf {
    let [commented, plain] = EXTENSIONS.map(|e| folder.join(format!("{stem}.{e}")));
    if commented.exists() { commented } else { plain }
}

/// `serde_json::from_str` for a text with comments.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(&plain(text))
}

/// `text` with spaces for its comments and for a comma before a closing bracket, so errors still
/// name the right line and column.
fn plain(text: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    let (mut quoted, mut comma) = (false, None);
    while let Some(c) = rest.next() {
        if quoted {
            out.push(c);
            match c {
                '\\' => out.extend(rest.next()),
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match (c, rest.peek()) {
            ('/', Some('/')) => {
                out.push(' ');
                while rest.next_if(|&c| c != '\n').is_some() {
                    out.push(' ');
                }
                continue;
            }
            ('/', Some('*')) => {
                out.push(' ');
                let mut star = false;
                // The `*` that opens it does not close it.
                out.extend(rest.next().map(|_| ' '));
                for c in rest.by_ref() {
                    out.push(if c == '\n' { c } else { ' ' });
                    if star && c == '/' {
                        break;
                    }
                    star = c == '*';
                }
                continue;
            }
            _ => {}
        }
        match c {
            '"' => quoted = true,
            '}' | ']' => {
                if let Some(at) = comma {
                    out[at] = ' ';
                }
            }
            _ => {}
        }
        if !c.is_whitespace() {
            comma = (c == ',').then_some(out.len());
        }
        out.push(c);
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn comments_and_last_commas_are_skipped_outside_strings() {
        let text = r#"// top
            { "a": "x//y\"/* */,]", /* a "quoted" ** / one
              over two lines **/ "b": [1, 2, /* none */ ], // end
              "c": {}, } /**/ // last"#;
        let value: Value = parse(text).unwrap();
        assert_eq!(value, json!({ "a": "x//y\"/* */,]", "b": [1, 2], "c": {} }));
        assert!(parse::<Value>("[1,, 2]").is_err());
        assert!(parse::<Value>("[1 /* no end").is_err());
    }

    #[test]
    fn errors_name_the_place_in_the_commented_text() {
        let place = |text| {
            let error = parse::<Value>(text).unwrap_err();
            (error.line(), error.column())
        };
        assert_eq!(place("{ // one\n  \"a\": nope }"), (2, 9));
        assert_eq!(place("{ /* one\n */ \"a\": nope }"), (2, 11));
    }

    #[test]
    fn a_file_is_known_by_its_name_without_the_extension() {
        let of = |name: &str| stem(Path::new(name));
        assert_eq!(of("maps/M_ext.json").as_deref(), Some("m_ext"));
        assert_eq!(
            of("wall.outdoor.brick.JSONC").as_deref(),
            Some("wall.outdoor.brick")
        );
        assert_eq!((of("maps"), of("notes.txt")), (None, None));
    }
}

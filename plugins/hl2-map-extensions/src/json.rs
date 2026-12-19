//! Reads the plugin's JSON files, which may have `//` comments.

use serde::de::DeserializeOwned;
use std::borrow::Cow;

/// `serde_json::from_str` for a text with `//` comments.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(&uncommented(text))
}

/// `text` without its `//` comments, every other character where it was, so errors still name
/// the right line and column.
fn uncommented(text: &str) -> Cow<'_, str> {
    if !text.contains("//") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = rest.next() {
        match c {
            '\\' if quoted => {
                out.push(c);
                out.extend(rest.next());
                continue;
            }
            '"' => quoted = !quoted,
            '/' if !quoted && rest.peek() == Some(&'/') => {
                while rest.next_if(|&c| c != '\n').is_some() {}
                continue;
            }
            _ => (),
        }
        out.push(c);
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_skipped_outside_strings() {
        let text = "// top\n{ \"a\": \"x//y\\\"//\", // end\n  \"b\": 1 } // last";
        let value: serde_json::Value = parse(text).unwrap();
        assert_eq!(value["a"], "x//y\"//");
        assert_eq!(value["b"], 1);
        let error = parse::<serde_json::Value>("{ // one\n  \"a\": nope }").unwrap_err();
        assert_eq!((error.line(), error.column()), (2, 9));
    }
}

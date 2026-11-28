//! JSON with comments and trailing commas (the C++ version parsed its files
//! with `allow_comments` / `allow_trailing_commas`).

/// Removes `//` and `/* */` comments and trailing commas outside strings, so
/// the result can be fed to `serde_json`.
pub fn strip(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        out.push(n);
                    }
                }
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = '\0';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    if n == '\n' {
                        out.push('\n');
                    }
                    prev = n;
                }
            }
            '}' | ']' => {
                // Drop a trailing comma (ignoring whitespace after it).
                let trimmed = out.trim_end_matches(char::is_whitespace).len();
                if out[..trimmed].ends_with(',') {
                    out.remove(trimmed - 1);
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Parses JSONC into `T`.
pub fn from_str<T: serde::de::DeserializeOwned>(src: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(&strip(src))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips() {
        let src = r#"{
            // comment "quoted"
            "a": "x // not a comment", /* block
            comment */ "b": [1, 2,],
            "c": "\"/*\"",
        }"#;
        let v: serde_json::Value = from_str(src).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"], serde_json::json!([1, 2]));
        assert_eq!(v["c"], "\"/*\"");
    }
}

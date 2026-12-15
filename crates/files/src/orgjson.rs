//! JSON written exactly as 0.20.4's Android `org.json` writes it, so files and kept values the rewrite writes are byte
//! for byte what 0.20.4 writes (and 0.20.4 reads them back): keys in the order they were put, `/` written as `\/`,
//! control characters as `\u00xx`, and `toString(2)`'s layout (two spaces, `": "` after a key, `[]` and `{}` when
//! empty).

use serde_json::Value;

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) <= 0x1F => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn number(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    match n.as_f64() {
        // a whole double is written as a long (JSONObject.numberToString)
        Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => format!("{}", f as i64),
        Some(f) => format!("{f}"),
        None => "0".into(),
    }
}

fn write(out: &mut String, v: &Value, indent: usize, depth: usize) {
    let nl = |out: &mut String, d: usize| {
        if indent > 0 {
            out.push('\n');
            out.push_str(&" ".repeat(indent * d));
        }
    };
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number(n)),
        Value::String(s) => string(out, s),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                write(out, x, indent, depth + 1);
            }
            if !a.is_empty() {
                nl(out, depth);
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                string(out, k);
                out.push_str(if indent > 0 { ": " } else { ":" });
                write(out, x, indent, depth + 1);
            }
            if !o.is_empty() {
                nl(out, depth);
            }
            out.push('}');
        }
    }
}

/// `toString()`: on one line.
pub fn compact(v: &Value) -> String {
    let mut s = String::new();
    write(&mut s, v, 0, 0);
    s
}

/// `toString(indent)`: laid out over lines.
pub fn pretty(v: &Value, indent: usize) -> String {
    let mut s = String::new();
    write(&mut s, v, indent, 0);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_org_json() {
        let v = json!({"app": "plenty-files", "version": 1, "clouds": [{"address": "https://a/b", "extra": {}}], "e": []});
        assert_eq!(
            compact(&v),
            r#"{"app":"plenty-files","version":1,"clouds":[{"address":"https:\/\/a\/b","extra":{}}],"e":[]}"#
        );
        assert_eq!(
            pretty(&v, 2),
            "{\n  \"app\": \"plenty-files\",\n  \"version\": 1,\n  \"clouds\": [\n    {\n      \"address\": \"https:\\/\\/a\\/b\",\n      \"extra\": {}\n    }\n  ],\n  \"e\": []\n}"
        );
        assert_eq!(compact(&json!("a\u{1}\"\n")), "\"a\\u0001\\\"\\n\"");
        assert_eq!(compact(&json!(2.0)), "2");
    }
}

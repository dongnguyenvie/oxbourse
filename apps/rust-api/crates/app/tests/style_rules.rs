//! Source rules the compiler does not check: the shape of a module's log lines (ENG-607) and the
//! reason of every lint `allow` (ENG-609). Reads the files under `crates/`; needs no database.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

/// Every `.rs` file of a `src` folder under `dir`.
fn sources(dir: &Path, in_src: bool, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            let src = in_src || path.file_name().is_some_and(|n| n == "src");
            sources(&path, src, out);
        } else if in_src && path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn files(under: &str) -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut paths = Vec::new();
    sources(&crates.join(under), false, &mut paths);
    paths.sort();
    assert!(!paths.is_empty(), "no sources under crates/{under}");
    paths
        .into_iter()
        .map(|p| {
            let name = p.strip_prefix(crates).unwrap().display().to_string();
            (name, fs::read_to_string(&p).unwrap())
        })
        .collect()
}

/// One log macro call: its fields (the arguments before the message) and its message.
struct LogCall {
    line: usize,
    fields: Vec<String>,
    message: Option<String>,
}

fn log_calls(source: &str) -> Vec<LogCall> {
    let mut calls = Vec::new();
    for level in ["error!(", "warn!(", "info!(", "debug!(", "trace!("] {
        for (at, _) in source.match_indices(&format!("tracing::{level}")) {
            let body = &source[at + "tracing::".len() + level.len()..];
            let (mut depth, mut text, mut escaped) = (0_i32, false, false);
            let mut args = vec![String::new()];
            for c in body.chars() {
                if text {
                    text = escaped || c != '"';
                    escaped = !escaped && c == '\\';
                } else {
                    match c {
                        '"' => text = true,
                        '(' | '[' | '{' => depth += 1,
                        ')' if depth == 0 => break,
                        ')' | ']' | '}' => depth -= 1,
                        ',' if depth == 0 => {
                            args.push(String::new());
                            continue;
                        }
                        _ => {}
                    }
                }
                args.last_mut().unwrap().push(c);
            }
            let mut args: Vec<String> = args
                .iter()
                .map(|a| a.trim().to_owned())
                .filter(|a| !a.is_empty())
                .collect();
            let message = args
                .last()
                .and_then(|a| a.strip_prefix('"'))
                .and_then(|a| a.strip_suffix('"'))
                .map(str::to_owned);
            if message.is_some() {
                args.pop();
            }
            calls.push(LogCall {
                line: source[..at].matches('\n').count() + 1,
                fields: args,
                message,
            });
        }
    }
    calls
}

/// `"<area>: <prose>"`: the area is lowercase words, the prose is not an event id.
fn is_prose(message: &str) -> bool {
    message.split_once(": ").is_some_and(|(area, prose)| {
        !area.is_empty()
            && area
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || " .-".contains(c))
            && prose.contains(' ') | !prose.contains('_')
    })
}

/// The name of a field: `a = x`, `%a` and `?a` are all `a`.
fn field_name(field: &str) -> &str {
    field
        .split('=')
        .next()
        .unwrap_or(field)
        .trim()
        .trim_start_matches(['%', '?'])
}

#[test]
fn module_log_lines_are_prose_and_name_the_member_member_id() {
    let mut bad = Vec::new();
    for (file, source) in files("modules") {
        for call in log_calls(&source) {
            if let Some(m) = &call.message
                && !is_prose(m)
            {
                bad.push(format!("{file}:{}: message {m:?}", call.line));
            }
            for field in &call.fields {
                if ["member", "account", "wallet", "user", "user_id"].contains(&field_name(field)) {
                    bad.push(format!("{file}:{}: field {field:?}", call.line));
                }
            }
        }
    }
    assert!(bad.is_empty(), "ENG-607:\n{}", bad.join("\n"));
}

#[test]
fn every_lint_allow_says_why_and_no_struct_allows_dead_code() {
    let mut bad = Vec::new();
    for under in ["app", "bins", "engines", "infra", "kernel", "modules"] {
        for (file, source) in files(under) {
            let lines: Vec<&str> = source.lines().map(str::trim).collect();
            for (i, line) in lines.iter().enumerate() {
                if !line.starts_with("#[allow(") {
                    continue;
                }
                // the attribute may span lines
                let end = (i..lines.len())
                    .find(|&j| lines[j].contains(")]"))
                    .unwrap_or(i);
                let attribute = lines[i..=end].join(" ");
                if !attribute.contains("reason = \"") {
                    bad.push(format!("{file}:{}: no reason: {attribute}", i + 1));
                }
                let item = lines[end + 1..]
                    .iter()
                    .find(|l| !l.starts_with('#') && !l.starts_with("//"));
                if attribute.contains("dead_code") && item.is_some_and(|l| l.contains("struct ")) {
                    bad.push(format!("{file}:{}: struct-wide dead_code", i + 1));
                }
            }
        }
    }
    assert!(bad.is_empty(), "ENG-609:\n{}", bad.join("\n"));
}

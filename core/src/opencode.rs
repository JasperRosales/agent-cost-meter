//! Parser for OpenCode session storage.
//!
//! Layout (Linux): `~/.local/share/opencode/project/<escaped-path>/storage/
//! session/message/<session-id>/<message-id>/part/*.json` — assistant parts
//! carry `modelID`, `providerID` and `tokens` in various shapes. This parser
//! is deliberately tolerant: it walks all `.json` files, and accepts usage on
//! any object that has a `tokens` (or `usage`) field.

use crate::UsageRecord;
use serde_json::Value;
use std::path::Path;

/// `<project-dir>/storage/session/message/<session>/<msg>/part/x.json` — walk
/// up from a part file to find the project name (the escaped path component).
fn project_from_path(path: &Path) -> String {
    let mut cur = path.parent();
    while let Some(p) = cur {
        if p.file_name().map_or(false, |n| n == "storage") {
            // project dir is two levels above storage
            if let Some(proj) = p.parent().and_then(|d| d.file_name()) {
                return escape_to_name(&proj.to_string_lossy());
            }
        }
        cur = p.parent();
    }
    "unknown".into()
}

/// OpenCode escapes project paths like `home-user-projects-foo` (no leading dash).
fn escape_to_name(s: &str) -> String {
    s.rsplit('-').next().unwrap_or(s).to_string()
}

pub fn parse_file(path: &Path) -> Vec<UsageRecord> {
    let Ok(v) = serde_json::from_str::<Value>(
        &std::fs::read_to_string(path).unwrap_or_default(),
    ) else {
        return Vec::new();
    };

    // Accept either a bare part object or an array of parts.
    let objs: Vec<&Value> = match &v {
        Value::Array(a) => a.iter().collect(),
        _ => vec![&v],
    };

    let project = project_from_path(path);
    let mut out = Vec::new();

    for obj in objs {
        let role = obj.get("role").and_then(|r| r.as_str());
        if role != Some("assistant") {
            continue;
        }
        let tokens = obj.get("tokens").or_else(|| obj.get("usage"));
        let Some(tokens) = tokens else { continue };

        let get_u64 = |obj: &Value, keys: &[&str]| -> u64 {
            for k in keys {
                if let Some(n) = obj.get(k).and_then(|n| n.as_u64()) {
                    return n;
                }
            }
            0
        };
        let input = get_u64(tokens, &["input", "input_tokens"]);
        let output = get_u64(tokens, &["output", "output_tokens"]);
        let cache_read = get_u64(tokens, &["cache", "cache_read"]);
        let cache_write = get_u64(tokens, &["cache_write"]);

        if input + output + cache_read + cache_write == 0 {
            continue;
        }

        let model = obj
            .get("modelID")
            .or_else(|| obj.get("model"))
            .and_then(|m| m.as_str())
            .unwrap_or("unknown")
            .to_string();

        let ts = obj
            .get("time")
            .and_then(|t| t.get("created"))
            .and_then(|t| t.as_u64())
            .map(|ms| chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.to_rfc3339()))
            .flatten()
            .unwrap_or_else(|| "1970-01-01T00:00:00Z".into());

        out.push(UsageRecord {
            ts,
            tool: "opencode".into(),
            model,
            project: project.clone(),
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_write_tokens: cache_write,
        });
    }
    out
}

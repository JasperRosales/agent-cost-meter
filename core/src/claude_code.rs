//! Parser for Claude Code session logs: `~/.claude/projects/<project>/*.jsonl`
//!
//! Each line is a JSON object. Usage-bearing lines look like:
//! {"type":"assistant","timestamp":"2026-11-15T13:08:50.306Z",
//!  "message":{"model":"claude-opus-4-5","usage":{"input_tokens":2,
//!  "cache_creation_input_tokens":12917,"cache_read_input_tokens":8905,
//!  "output_tokens":217,...}},...}

use crate::UsageRecord;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub fn parse_file(path: &Path, project: &str) -> Vec<UsageRecord> {
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let mut out = Vec::new();
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };

        // Only assistant messages carry usage.
        if v.get("type").and_then(|t| t.as_str()) != Some("assistant") {
            continue;
        }
        let Some(msg) = v.get("message") else { continue };
        let Some(usage) = msg.get("usage") else { continue };
        let Some(model) = msg.get("model").and_then(|m| m.as_str()) else { continue };
        let Some(ts) = v.get("timestamp").and_then(|t| t.as_str()) else { continue };

        let get = |k: &str| usage.get(k).and_then(|n| n.as_u64()).unwrap_or(0);
        let input = get("input_tokens");
        let output = get("output_tokens");
        let cache_read = get("cache_read_input_tokens");
        let cache_write = get("cache_creation_input_tokens");

        // Skip pure-cache-keeper pings with no billable output? No — they still
        // cost via cache writes; keep everything with any token activity.
        if input + output + cache_read + cache_write == 0 {
            continue;
        }

        out.push(UsageRecord {
            ts: ts.to_string(),
            tool: "claude-code".into(),
            model: model.to_string(),
            project: project.to_string(),
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_write_tokens: cache_write,
        });
    }
    out
}

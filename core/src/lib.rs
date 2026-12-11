use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod claude_code;
pub mod opencode;
pub mod price;

/// One normalized usage event from any supported tool.
#[derive(Debug, Clone, Serialize)]
pub struct UsageRecord {
    /// ISO 8601 UTC timestamp.
    pub ts: String,
    /// e.g. "claude-code", "opencode"
    pub tool: String,
    /// e.g. "claude-opus-4-5"
    pub model: String,
    /// Project the session belonged to (folder/workspace name).
    pub project: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

/// Cost of one model, USD per million tokens.
#[derive(Debug, Clone, Serialize)]
pub struct ModelPrice {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

/// Aggregated totals for one bucket (day/project/model).
#[derive(Debug, Default, Serialize)]
pub struct Bucket {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub cost_usd: f64,
    pub requests: u64,
}

impl Bucket {
    fn add(&mut self, r: &UsageRecord, p: Option<&ModelPrice>) {
        self.input_tokens += r.input_tokens;
        self.output_tokens += r.output_tokens;
        self.cache_read_tokens += r.cache_read_tokens;
        self.cache_write_tokens += r.cache_write_tokens;
        self.requests += 1;
        if let Some(p) = p {
            self.cost_usd += (r.input_tokens as f64 * p.input
                + r.output_tokens as f64 * p.output
                + r.cache_read_tokens as f64 * p.cache_read
                + r.cache_write_tokens as f64 * p.cache_write)
                / 1_000_000.0;
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    /// Per-day totals, sorted ascending, keyed "YYYY-MM-DD".
    pub days: BTreeMap<String, Bucket>,
    /// Per-project totals.
    pub projects: BTreeMap<String, Bucket>,
    /// Per-model totals.
    pub models: BTreeMap<String, Bucket>,
    pub totals: Bucket,
    /// Models we found but have no pricing for (costs are excluded for these).
    pub unpriced_models: Vec<String>,
    pub session_start: String,
}

pub fn day_of(ts: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|d| format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()))
}

/// Recursively collect files matching a suffix under `dir`.
fn collect_files(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files(&p, suffix, out);
        } else if p.extension().map_or(false, |e| e == suffix.trim_start_matches('.')) {
            out.push(p);
        }
    }
}

/// Parse a directory name like `-home-user-projects-myapp` into `myapp`.
/// Falls back to the raw name when it doesn't look like a path.
fn project_from_dir(name: &str) -> String {
    if name.starts_with('-') {
        name.rsplit('-').next().unwrap_or(name).to_string()
    } else {
        name.to_string()
    }
}

pub fn scan(claude_dir: Option<&Path>, opencode_dir: Option<&Path>) -> Report {
    let mut records: Vec<UsageRecord> = Vec::new();

    if let Some(dir) = claude_dir {
        let mut files = Vec::new();
        collect_files(dir, "jsonl", &mut files);
        for f in files {
            let project = f
                .parent()
                .map(|p| project_from_dir(&p.file_name().unwrap_or_default().to_string_lossy()))
                .unwrap_or_else(|| "unknown".into());
            records.extend(claude_code::parse_file(&f, &project));
        }
    }

    if let Some(dir) = opencode_dir {
        let mut files = Vec::new();
        collect_files(dir, "json", &mut files);
        for f in files {
            records.extend(opencode::parse_file(&f));
        }
    }

    aggregate(records)
}

/// Public entry for tests and embedders: aggregate pre-parsed records.
pub fn scan_records(records: Vec<UsageRecord>) -> Report {
    aggregate(records)
}

fn aggregate(records: Vec<UsageRecord>) -> Report {
    aggregate_impl(records)
}

fn aggregate_impl(records: Vec<UsageRecord>) -> Report {
    let mut report = Report::default();
    report.session_start = Utc::now().to_rfc3339();

    let mut unpriced = std::collections::BTreeSet::new();
    let mut earliest: Option<NaiveDate> = None;

    for r in &records {
        let cost_p = price::lookup(&r.model);
        if cost_p.is_none() {
            unpriced.insert(r.model.clone());
        }

        if let Some(day) = day_of(&r.ts) {
            report.days.entry(day.clone()).or_default().add(r, cost_p.as_ref());
            if let Ok(d) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") {
                earliest = Some(earliest.map_or(d, |e: NaiveDate| e.min(d)));
            }
        }
        report.projects.entry(r.project.clone()).or_default().add(r, cost_p.as_ref());
        report.models.entry(r.model.clone()).or_default().add(r, cost_p.as_ref());
        report.totals.add(r, cost_p.as_ref());
    }

    report.unpriced_models = unpriced.into_iter().collect();
    report
}

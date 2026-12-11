//! Pricing table: model name → (input, output, cache_read, cache_write) USD per
//! million tokens. Ship static, allow user overrides in the extension later.
//!
//! Names are matched by exact key first, then by prefix rules in `lookup`.

use crate::ModelPrice;

pub const PRICES: &[(&str, (f64, f64, f64, f64))] = &[
    // Anthropic — list prices, USD / Mtok
    ("claude-opus-5", (15.0, 75.0, 1.50, 18.75)),
    ("claude-sonnet-5", (3.0, 15.0, 0.30, 3.75)),
    ("claude-haiku-5", (1.0, 5.0, 0.10, 1.25)),
    ("claude-opus-4", (15.0, 75.0, 1.50, 18.75)),
    ("claude-sonnet-4", (3.0, 15.0, 0.30, 3.75)),
    ("claude-haiku-4", (1.0, 5.0, 0.10, 1.25)),
    ("claude-3-7-sonnet", (3.0, 15.0, 0.30, 3.75)),
    ("claude-3-5-sonnet", (3.0, 15.0, 0.30, 3.75)),
    ("claude-3-5-haiku", (0.80, 4.0, 0.08, 1.0)),
    ("claude-3-opus", (15.0, 75.0, 1.50, 18.75)),
    ("claude-3-haiku", (0.25, 1.25, 0.03, 0.30)),
    // OpenAI
    ("gpt-5", (1.25, 10.0, 0.125, 0.0)),
    ("gpt-4o", (2.50, 10.0, 1.25, 0.0)),
    ("gpt-4o-mini", (0.15, 0.60, 0.075, 0.0)),
    ("o3", (2.0, 8.0, 0.50, 0.0)),
    ("o4-mini", (1.10, 4.40, 0.275, 0.0)),
    // Google
    ("gemini-2.5-pro", (1.25, 10.0, 0.31, 0.0)),
    ("gemini-2.5-flash", (0.30, 2.50, 0.075, 0.0)),
    // Common local/open models (zero cost — listed so they count as "priced")
    ("ollama", (0.0, 0.0, 0.0, 0.0)),
    ("llama", (0.0, 0.0, 0.0, 0.0)),
    ("qwen", (0.0, 0.0, 0.0, 0.0)),
];

/// Look up pricing for a model name. Exact match first, then longest-prefix
/// match so e.g. `claude-opus-4-5-20251101` resolves to the `claude-opus-4` row.
pub fn lookup(model: &str) -> Option<ModelPrice> {
    let m = model.to_ascii_lowercase();
    if let Some((_, p)) = PRICES.iter().find(|(k, _)| m == *k) {
        return Some(mk(p));
    }
    let mut best: Option<(&str, (f64, f64, f64, f64))> = None;
    for entry in PRICES {
        if m.starts_with(entry.0) && best.map_or(true, |b| entry.0.len() > b.0.len()) {
            best = Some(*entry);
        }
    }
    best.map(|(_, p)| mk(&p))
}

fn mk(p: &(f64, f64, f64, f64)) -> ModelPrice {
    ModelPrice {
        input: p.0,
        output: p.1,
        cache_read: p.2,
        cache_write: p.3,
    }
}

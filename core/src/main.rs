use agent_cost_meter::{price, scan, scan_records, Report};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    match args.get(1).map(|s| s.as_str()) {
        Some("scan") => {
            let home = dirs_or_home();
            let claude = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".claude/projects"));
            let opencode = args
                .get(3)
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share/opencode/project"));

            let claude = if claude.exists() { Some(claude) } else { None };
            let opencode = if opencode.exists() { Some(opencode) } else { None };
            let report = scan(claude.as_deref(), opencode.as_deref());
            println!("{}", serde_json::to_string(&report).expect("serialize"));
        }
        Some("price") => {
            // `price <model>` → pricing JSON for debugging
            let model = args.get(2).map(|s| s.as_str()).unwrap_or("");
            match price::lookup(model) {
                Some(p) => println!("{}", serde_json::to_string(&p).unwrap()),
                None => {
                    eprintln!("no pricing for {model}");
                    std::process::exit(1);
                }
            }
        }
        _ => {
            eprintln!("usage: acm scan [claude-projects-dir] [opencode-project-dir]");
            eprintln!("       acm price <model>");
            std::process::exit(2);
        }
    }
}

fn dirs_or_home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

#[cfg(test)]
mod tests {
    use agent_cost_meter::claude_code;
    use agent_cost_meter::day_of;
    use agent_cost_meter::price;
    use agent_cost_meter::scan;
    use agent_cost_meter::UsageRecord;
    use std::io::Write;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("acm-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn parses_claude_code_usage_line() {
        let dir = tmpdir("claude");
        let proj = dir.join("-home-user-myproj");
        std::fs::create_dir_all(&proj).unwrap();
        let f = proj.join("session1.jsonl");
        let mut fh = std::fs::File::create(&f).unwrap();

        writeln!(fh, r#"{{"type":"session-owner","sessionId":"abc"}}"#).unwrap();
        writeln!(
            fh,
            r#"{{"type":"assistant","timestamp":"2026-12-10T10:00:00.000Z","message":{{"model":"claude-opus-4-5","usage":{{"input_tokens":10,"output_tokens":200,"cache_read_input_tokens":5000,"cache_creation_input_tokens":1000}}}}}}"#
        )
        .unwrap();
        writeln!(fh, "not json at all").unwrap();
        writeln!(
            fh,
            r#"{{"type":"user","timestamp":"2026-12-10T10:01:00.000Z","message":{{"role":"user","content":"hi"}}}}"#
        )
        .unwrap();
        drop(fh);

        let recs = claude_code::parse_file(&f, "myproj");
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.model, "claude-opus-4-5");
        assert_eq!(r.input_tokens, 10);
        assert_eq!(r.output_tokens, 200);
        assert_eq!(r.cache_read_tokens, 5000);
        assert_eq!(r.cache_write_tokens, 1000);
    }

    #[test]
    fn parses_full_scan_from_dirs() {
        let claude = tmpdir("scan-claude");
        let proj = claude.join("-home-user-projects-demo");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(
            proj.join("s1.jsonl"),
            r#"{"type":"assistant","timestamp":"2026-12-11T01:00:00.000Z","message":{"model":"claude-sonnet-4-5","usage":{"input_tokens":5,"output_tokens":42,"cache_read_input_tokens":100,"cache_creation_input_tokens":0}}}"#,
        )
        .unwrap();

        let report = scan(Some(&claude), None);
        assert_eq!(report.totals.requests, 1);
        assert_eq!(report.projects["demo"].requests, 1);
        assert_eq!(report.days.len(), 1);
        assert!(report.unpriced_models.is_empty(), "sonnet-4-5 should match prefix claude-sonnet-4");
    }

    #[test]
    fn price_prefix_matching() {
        assert!(price::lookup("claude-opus-4-5-20251101").is_some());
        assert!(price::lookup("totally-unknown-model").is_none());
        let p = price::lookup("CLAUDE-SONNET-4-5").unwrap();
        assert_eq!(p.input, 3.0);
    }

    #[test]
    fn aggregates_and_costs() {
        let mk = |ts: &str, out: u64| UsageRecord {
            ts: ts.into(),
            tool: "claude-code".into(),
            model: "claude-opus-4-5".into(),
            project: "demo".into(),
            input_tokens: 100,
            output_tokens: out,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
        };
        let recs = vec![mk("2026-12-09T01:00:00Z", 50), mk("2026-12-10T02:00:00Z", 70)];
        let report = agent_cost_meter::scan_records(recs);
        assert_eq!(report.days.len(), 2);
        assert_eq!(report.projects["demo"].requests, 2);
        // opus 4: in 15, out 75 per Mtok
        // 2 records * 100 input = 200 input, 50+70=120 output
        let expected = (200.0 * 15.0 + 120.0 * 75.0) / 1_000_000.0;
        assert!((report.totals.cost_usd - expected).abs() < 1e-9);
    }

    #[test]
    fn day_extraction() {
        assert_eq!(day_of("2026-12-10T05:00:00Z").unwrap(), "2026-12-10");
        assert!(day_of("garbage").is_none());
    }
}

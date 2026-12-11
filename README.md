# Agent Cost Meter

Local-first VS Code extension that meters your AI coding agent spend — Claude Code and OpenCode — from the logs already on your machine. No cloud, no accounts, no telemetry.

## How it works

```
~/.claude/projects/**/*.jsonl      ┐
                                   ├─►  Rust core (agent-cost-meter binary)
~/.local/share/opencode/ (SQLite)  ┘         │  parses logs, prices tokens,
                                             ▼  aggregates by day/project/model
                                    JSON report on stdout
                                             │
                                  VS Code extension (TypeScript shell)
                                             │
                                    status bar + dashboard webview
```

- **Rust core** (`core/`): all parsing, pricing, aggregation. A single dependency-light binary, fully unit-tested with `cargo test`. Usable standalone as a CLI.
- **TS shell** (`extension/`): manifest, status bar item, dashboard webview. Just spawns the binary and renders its JSON.

## CLI usage

```sh
cd core
cargo build --release
./target/release/agent-cost-meter scan            # full JSON report to stdout
./target/release/agent-cost-meter price claude-opus-4-5   # pricing lookup debug
```

## Extension development

```sh
cd extension
npm install
cp ../core/target/release/agent-cost-meter bin/agent-cost-meter
npx tsc -p ./
# F5 in VS Code opens an Extension Development Host
```

The shell looks for the binary in this order:
1. `agentCostMeter.binaryPath` setting (explicit override)
2. `extension/bin/agent-cost-meter` (bundled, used when packaged)
3. `core/target/release|debug/agent-cost-meter` (dev checkout)
4. `agent-cost-meter` on `PATH`

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `agentCostMeter.budgetUsdPerDay` | `50` | Status bar turns red above this, amber at 80% |
| `agentCostMeter.refreshIntervalMinutes` | `5` | Re-scan cadence |
| `agentCostMeter.claudeCodePath` | `~/.claude/projects` | Claude Code log dir |
| `agentCostMeter.opencodePath` | `~/.local/share/opencode/project` | OpenCode storage |
| `agentCostMeter.customPricing` | `{}` | Per-model price overrides (USD/Mtok) |

## Pricing

Ships with a static table of list prices (Anthropic, OpenAI, Google). Models are matched by exact name, then longest-prefix, so `claude-opus-5-5-2026xxxx` resolves to the `claude-opus-5` row. Unknown models are counted but costed at $0 and listed under `unpriced_models` in the report, so you can spot and add them.

## Packaging & platform binaries

The extension is a thin shell around a native binary, so shipping means bundling per-platform binaries. Two options:

- **One VSIX per platform** using `vsce package --target linux-x64`, `darwin-arm64`, `win32-x64`, etc., with the matching binary in `bin/`.
- **Single VSIX** with all binaries (larger download, simpler publishing).

CI sketch (GitHub Actions `matrix: [linux-x64, darwin-arm64, darwin-x64, win32-x64, linux-arm64]`): `cargo build --release --target <triple>` → copy binary into `extension/bin/agent-cost-meter-<target>` → `vsce package --target <target>`.

## Status

- [x] Claude Code JSONL parser (verified against 665 real session files)
- [x] Aggregation: day / project / model / totals, cache token classes priced separately
- [x] Static pricing table with prefix matching + unpriced-model reporting
- [x] Status bar item with budget thresholds
- [x] Dashboard webview (budget bar, by-day, by-project, by-model tables)
- [ ] OpenCode SQLite reader (`opencode.db` — schema identified, parser stubbed)
- [ ] Cross-platform binary build matrix
- [ ] Remote pricing fallback + user pricing overrides applied in core
- [ ] uPlot chart in dashboard (currently tables)

## License

MIT

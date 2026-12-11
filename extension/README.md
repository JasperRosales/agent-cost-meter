# Agent Cost Meter

Meter your AI coding agent spend without leaving VS Code — or sending a single byte anywhere.

Agent Cost Meter reads the session logs that **Claude Code** and **OpenCode** already write to your machine, prices every request against real model rates, and shows you what you're spending right in the status bar.

> 🔒 **Local-first.** No accounts, no cloud sync, no telemetry. All parsing and math happens in a tiny Rust binary on your own machine.

![status bar](https://raw.githubusercontent.com/JasperRosales/agent-cost-meter/main/docs/statusbar.png)

## Why

Agent coding tools burn tokens fast — and cache pricing means your real bill can be wildly different from what a token counter suggests. Agent Cost Meter tracks **input, output, cache-read, and cache-write tokens separately**, each priced at its own rate, so the numbers actually match your invoice.

## Features

- **Status bar meter** — today's spend at a glance, refreshed automatically
- **Daily budget** — the meter turns amber at 80% of budget, red when you blow past it
- **Dashboard** — full breakdown by day, by project, and by model
- **Cache-aware pricing** — cache reads and writes priced separately, because they should be
- **Multi-tool** — Claude Code and OpenCode logs, normalized into one report
- **Zero config** — finds your logs at their default locations automatically

## Getting started

### Install from the Marketplace

1. Open VS Code
2. Press `Ctrl+P` / `Cmd+P` and run: `ext install agent-cost-meter`
   - Or search "Agent Cost Meter" in the Extensions view (`Ctrl+Shift+X`)
3. Reload VS Code when prompted

### What you'll see

| Element | Location | What it shows |
|---|---|---|
| **Status bar meter** | Bottom-right corner | Today's spend vs. daily budget (e.g. `$4.12 / $50.00 today`) |
| **Dashboard** | Activity bar (⚡ icon) | Full breakdown by day, project, and model |

The status bar updates automatically every 5 minutes (configurable). Colors indicate budget health:
- **Green** — under 80% of daily budget
- **Amber** — 80–100% of budget
- **Red** — over budget

### Opening the dashboard

- **Click the status bar item** — opens the Agent Cost Meter panel in the sidebar
- **Command Palette** (`Ctrl+Shift+P`) → `Agent Cost Meter: Open Dashboard`
- **Command Palette** → `Agent Cost Meter: Refresh Now` — forces an immediate re-scan

### First-run verification

After reload, the status bar should show `$0.00 / $50.00 today` (or whatever your logs contain). If it shows `—`:
1. Run `Agent Cost Meter: Refresh Now` from the Command Palette
2. Check the dashboard's **Unpriced Models** panel — unknown models cost $0 but are listed there
3. Verify your log paths in Settings (`agentCostMeter.claudeCodePath`, `agentCostMeter.opencodePath`)

### Using custom pricing

If a model you use isn't in the built-in table, it appears under **Unpriced Models** in the dashboard. Add pricing via Settings (`Ctrl+,` → search "Agent Cost Meter" → `Custom Pricing` → `Edit in settings.json`):

```jsonc
{
  "agentCostMeter.customPricing": {
    "my-custom-model": {
      "input": 1.0,       // $ per 1M input tokens
      "output": 5.0,      // $ per 1M output tokens
      "cacheRead": 0.1,   // $ per 1M cache-read tokens
      "cacheWrite": 1.0   // $ per 1M cache-write tokens
    }
  }
}
```

Changes apply immediately — no reload needed.

### CLI usage (outside VS Code)

The bundled binary works standalone:

```sh
# Find the binary (bundled with extension)
code --list-extensions --show-versions | grep agent-cost-meter
# ~/.vscode/extensions/jasperrosales.agent-cost-meter-*/bin/agent-cost-meter scan

# Or build from source
cd core && cargo build --release
./target/release/agent-cost-meter scan
```

Output is JSON — pipe it to `jq` for exploration:

```sh
agent-cost-meter scan | jq '.totals.cost_usd'
agent-cost-meter scan | jq '.days["2026-12-10"]'
```

### Troubleshooting

| Symptom | Fix |
|---|---|
| Status bar shows `—` | Run `Agent Cost Meter: Refresh Now`; check log paths in Settings |
| "Binary not found" error | Set `agentCostMeter.binaryPath` to a custom build, or reinstall extension |
| Wrong project names | Projects are derived from folder names; see `agentCostMeter.claudeCodePath` |
| Model shows as unpriced | Add it to `agentCostMeter.customPricing` (see above) |
| OpenCode not detected | Not yet fully implemented — only SQLite storage is read, and schema may differ by version |


## Settings

| Setting | Default | Description |
|---|---|---|
| `agentCostMeter.budgetUsdPerDay` | `50` | Daily budget in USD. The status bar warns at 80%, errors above 100%. |
| `agentCostMeter.refreshIntervalMinutes` | `5` | How often to re-scan your logs. |
| `agentCostMeter.claudeCodePath` | `~/.claude/projects` | Where Claude Code writes session logs. |
| `agentCostMeter.opencodePath` | `~/.local/share/opencode/project` | Where OpenCode writes session data. |
| `agentCostMeter.customPricing` | `{}` | Override prices for specific models (USD per million tokens). |
| `agentCostMeter.binaryPath` | *(bundled)* | Path to the meter binary, if you want to use your own build. |

### Custom pricing example

```json
{
  "agentCostMeter.customPricing": {
    "claude-opus-5-5": { "input": 15.0, "output": 75.0, "cacheRead": 1.5, "cacheWrite": 18.75 }
  }
}
```

Models the meter doesn't recognize still get counted — they just cost $0 until you price them, and the dashboard lists them under **Unpriced Models** so you never silently miss spend.

## How it works

```
Claude Code logs (JSONL)  ─┐
                           ├─► Rust core ─► JSON report ─► status bar + dashboard
OpenCode storage (SQLite) ─┘
```

The heavy lifting lives in a small Rust binary bundled with the extension (~450 KB). It reads your log directories, extracts per-request token usage, applies pricing, and aggregates by day / project / model. The VS Code side just renders the result.

Want to use it outside VS Code? The same binary is a standalone CLI:

```sh
agent-cost-meter scan        # full JSON report to stdout
```

## Privacy

- Reads only agent log files on your local disk
- Makes **no network requests** — ever
- Stores nothing outside your own logs; the report lives in memory

## Supported tools

| Tool | Status |
|---|---|
| Claude Code | ✅ Full support |
| OpenCode | 🚧 In progress (SQLite storage) |

More tools welcome — each one is just a log parser away.

## Known limitations

- Pricing is a static table of list prices; discounts, plans, and subscription credits aren't reflected (use `customPricing` to tune)
- Day boundaries are UTC
- Only models matched in the pricing table contribute to cost — check the Unpriced Models panel

## Release notes

### 0.1.0

- Initial release
- Claude Code log parsing (JSONL, cache-token-aware)
- Status bar meter with daily budget thresholds
- Dashboard: by-day, by-project, by-model breakdowns
- Static pricing table with prefix matching + custom overrides

## License

MIT

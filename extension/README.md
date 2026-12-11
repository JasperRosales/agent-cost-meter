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

1. Install the extension
2. Reload VS Code
3. That's it — the status bar shows today's spend, using logs you already have

Click the status bar item (or run **Agent Cost Meter: Open Dashboard** from the command palette) to see the full breakdown.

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

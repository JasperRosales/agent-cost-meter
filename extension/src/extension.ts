import * as vscode from 'vscode';
import * as path from 'path';
import * as os from 'os';
import { spawn } from 'child_process';

interface UsageRecord {
  ts: string;
  tool: string;
  model: string;
  project: string;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_write_tokens: number;
}

interface Bucket {
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_write_tokens: number;
  cost_usd: number;
  requests: number;
}

interface Report {
  days: Record<string, Bucket>;
  projects: Record<string, Bucket>;
  models: Record<string, Bucket>;
  totals: Bucket;
  unpriced_models: string[];
  session_start: string;
}

interface ModelPrice {
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
}

interface Config {
  claudeCodePath: string;
  opencodePath: string;
  budgetUsdPerDay: number;
  refreshIntervalMinutes: number;
  customPricing: Record<string, ModelPrice>;
}

let statusBarItem: vscode.StatusBarItem;
let refreshTimer: NodeJS.Timeout | undefined;
let currentReport: Report | null = null;
let webview: vscode.Webview | undefined;
let binaryPath: string;

function expandHome(p: string): string {
  if (p.startsWith('~/')) {
    return path.join(os.homedir(), p.slice(2));
  }
  return p;
}

function getConfig(): Config {
  const cfg = vscode.workspace.getConfiguration('agentCostMeter');
  return {
    claudeCodePath: expandHome(cfg.get<string>('claudeCodePath') || '~/.claude/projects'),
    opencodePath: expandHome(cfg.get<string>('opencodePath') || '~/.local/share/opencode/project'),
    budgetUsdPerDay: cfg.get<number>('budgetUsdPerDay') || 50,
    refreshIntervalMinutes: cfg.get<number>('refreshIntervalMinutes') || 5,
    customPricing: cfg.get<Record<string, ModelPrice>>('customPricing') || {},
  };
}

function findBinary(): string {
  // 1. Explicit user override
  const configured = vscode.workspace.getConfiguration('agentCostMeter').get<string>('binaryPath');
  if (configured) {
    const p = expandHome(configured);
    try {
      require('fs').accessSync(p, require('fs').constants.X_OK);
      return p;
    } catch {
      console.warn(`[Agent Cost Meter] agentCostMeter.binaryPath "${p}" not found/executable, falling back`);
    }
  }
  // 2. Bundled binary (packaged extension) 3. dev checkout 4. PATH
  const candidates = [
    path.join(__dirname, '..', 'bin', 'agent-cost-meter'),
    path.join(__dirname, '..', '..', 'core', 'target', 'release', 'agent-cost-meter'),
    path.join(__dirname, '..', '..', 'core', 'target', 'debug', 'agent-cost-meter'),
    'agent-cost-meter',
  ];
  for (const c of candidates) {
    try {
      require('fs').accessSync(c, require('fs').constants.X_OK);
      return c;
    } catch {
      // continue
    }
  }
  return candidates[candidates.length - 1];
}

async function runScan(): Promise<Report | null> {
  const cfg = getConfig();
  return new Promise((resolve) => {
    const proc = spawn(binaryPath, ['scan', cfg.claudeCodePath, cfg.opencodePath], {
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    let stdout = '';
    proc.stdout.on('data', (chunk) => { stdout += chunk.toString(); });
    proc.on('close', (code) => {
      if (code === 0) {
        try {
          const report = JSON.parse(stdout) as Report;
          resolve(report);
        } catch (e) {
          console.error('[Agent Cost Meter] Failed to parse binary output:', e);
          resolve(null);
        }
      } else {
        console.error('[Agent Cost Meter] Binary exited with code', code);
        resolve(null);
      }
    });
    proc.on('error', (e) => {
      console.error('[Agent Cost Meter] Failed to spawn binary:', e);
      resolve(null);
    });
  });
}

function formatMoney(n: number): string {
  if (n >= 100) return `$${n.toFixed(2)}`;
  if (n >= 1) return `$${n.toFixed(2)}`;
  return `$${n.toFixed(4)}`;
}

function formatTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function updateStatusBar(report: Report | null) {
  if (!report) {
    statusBarItem.text = '$(pulse) Agent Cost: —';
    statusBarItem.tooltip = 'Agent Cost Meter: no data';
    statusBarItem.color = undefined;
    return;
  }

  const today = new Date().toISOString().split('T')[0];
  const todayCost = report.days[today]?.cost_usd ?? 0;
  const budget = getConfig().budgetUsdPerDay;

  statusBarItem.text = `$(pulse) ${formatMoney(todayCost)} / ${formatMoney(budget)} today`;
  statusBarItem.tooltip = `Agent Cost Meter — Today: ${formatMoney(todayCost)} | Total: ${formatMoney(report.totals.cost_usd)} | ${report.totals.requests} requests`;

  if (todayCost > budget) {
    statusBarItem.color = new vscode.ThemeColor('statusBarItem.errorBackground');
  } else if (todayCost > budget * 0.8) {
    statusBarItem.color = new vscode.ThemeColor('statusBarItem.warningBackground');
  } else {
    statusBarItem.color = undefined;
  }
}

function getDashboardHtml(report: Report | null): string {
  const cfg = getConfig();
  const budget = cfg.budgetUsdPerDay;
  const today = new Date().toISOString().split('T')[0];
  const todayCost = report?.days[today]?.cost_usd ?? 0;
  const totalCost = report?.totals.cost_usd ?? 0;

  const days = report ? Object.entries(report.days).sort(([a], [b]) => b.localeCompare(a)) : [];
  const projects = report ? Object.entries(report.projects).sort(([, a], [, b]) => b.cost_usd - a.cost_usd) : [];
  const models = report ? Object.entries(report.models).sort(([, a], [, b]) => b.cost_usd - a.cost_usd) : [];

  const pct = budget > 0 ? Math.min(100, (todayCost / budget) * 100) : 0;
  const barColor = todayCost > budget ? 'var(--charts-red)' : todayCost > budget * 0.8 ? 'var(--charts-yellow)' : 'var(--charts-green)';

  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Agent Cost Meter</title>
  <style>
    body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 16px; line-height: 1.5; }
    .header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 24px; }
    .header h1 { margin: 0; font-size: 1.3rem; }
    .budget-bar { height: 8px; background: var(--vscode-progressBar-background); border-radius: 4px; overflow: hidden; margin: 8px 0 16px; }
    .budget-fill { height: 100%; background: ${barColor}; width: ${pct}%; transition: width 0.3s; }
    .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 16px; }
    .card { background: var(--vscode-editor-background); border: 1px solid var(--vscode-panel-border); border-radius: 6px; padding: 16px; }
    .card h2 { margin: 0 0 12px; font-size: 0.95rem; color: var(--vscode-descriptionForeground); text-transform: uppercase; letter-spacing: 0.5px; }
    .big { font-size: 2rem; font-weight: 600; margin: 8px 0; }
    .muted { color: var(--vscode-descriptionForeground); font-size: 0.85rem; }
    table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
    th, td { padding: 6px 10px; text-align: left; border-bottom: 1px solid var(--vscode-panel-border); }
    th { color: var(--vscode-descriptionForeground); font-weight: 500; }
    tr:hover td { background: var(--vscode-list-hoverBackground); }
    .num { font-variant-numeric: tabular-nums; text-align: right; }
    .badge { display: inline-block; padding: 2px 6px; border-radius: 3px; font-size: 0.7rem; background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); }
    .refresh-btn { margin-top: 16px; padding: 8px 16px; background: var(--vscode-button-background); color: var(--vscode-button-foreground); border: none; border-radius: 4px; cursor: pointer; }
    .refresh-btn:hover { background: var(--vscode-button-hoverBackground); }
  </style>
</head>
<body>
  <div class="header">
    <h1>⚡ Agent Cost Meter</h1>
    <span class="badge">${new Date().toLocaleDateString()}</span>
  </div>

  <div class="card">
    <h2>Today's Budget</h2>
    <div class="big">${formatMoney(todayCost)} / ${formatMoney(budget)}</div>
    <div class="budget-bar"><div class="budget-fill"></div></div>
    <div class="muted">${pct.toFixed(0)}% of daily budget · Total all-time: ${formatMoney(totalCost)}</div>
  </div>

  <div class="grid">
    <div class="card">
      <h2>By Day (last 14)</h2>
      <table>
        <thead><tr><th>Date</th><th class="num">Cost</th><th class="num">Requests</th><th class="num">In</th><th class="num">Out</th><th class="num">Cache R</th><th class="num">Cache W</th></tr></thead>
        <tbody>
          ${days.slice(0, 14).map(([d, b]) => `
            <tr><td>${escapeHtml(d)}</td><td class="num">${formatMoney(b.cost_usd)}</td><td class="num">${b.requests}</td><td class="num">${formatTokens(b.input_tokens)}</td><td class="num">${formatTokens(b.output_tokens)}</td><td class="num">${formatTokens(b.cache_read_tokens)}</td><td class="num">${formatTokens(b.cache_write_tokens)}</td></tr>
          `).join('')}
        </tbody>
      </table>
    </div>

    <div class="card">
      <h2>By Project</h2>
      <table>
        <thead><tr><th>Project</th><th class="num">Cost</th><th class="num">Requests</th></tr></thead>
        <tbody>
          ${projects.slice(0, 20).map(([p, b]) => `
            <tr><td>${escapeHtml(p || '(unknown)')}</td><td class="num">${formatMoney(b.cost_usd)}</td><td class="num">${b.requests}</td></tr>
          `).join('')}
        </tbody>
      </table>
    </div>

    <div class="card">
      <h2>By Model</h2>
      <table>
        <thead><tr><th>Model</th><th class="num">Cost</th><th class="num">Requests</th></tr></thead>
        <tbody>
          ${models.slice(0, 20).map(([m, b]) => `
            <tr><td>${escapeHtml(m)}</td><td class="num">${formatMoney(b.cost_usd)}</td><td class="num">${b.requests}</td></tr>
          `).join('')}
        </tbody>
      </table>
    </div>
  </div>

  ${report?.unpriced_models.length ? `
  <div class="card" style="margin-top: 16px; border-color: var(--charts-yellow);">
    <h2>⚠ Unpriced Models</h2>
    <p class="muted">No pricing data for: ${report.unpriced_models.map(escapeHtml).join(', ')}. Add custom pricing in settings.</p>
  </div>
  ` : ''}

  <button class="refresh-btn" id="refresh-btn">Refresh Now</button>
  <script>
    const vscode = acquireVsCodeApi();
    document.getElementById('refresh-btn').addEventListener('click', () => {
      vscode.postMessage('refresh');
    });
    // Fallback: reload when the extension signals new data
    window.addEventListener('message', e => { if (e.data === 'refresh') location.reload(); });
  </script>
</body>
</html>`;
}

export async function activate(context: vscode.ExtensionContext) {
  console.log('[Agent Cost Meter] Activating...');
  binaryPath = findBinary();
  console.log('[Agent Cost Meter] Using binary:', binaryPath);

  // Status bar
  statusBarItem = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 100);
  statusBarItem.command = 'agentCostMeter.openDashboard';
  statusBarItem.show();
  context.subscriptions.push(statusBarItem);

  // Webview provider - register IMMEDIATELY before any async work
  const provider = {
    resolveWebviewView: (webviewView: vscode.WebviewView) => {
      console.log('[Agent Cost Meter] resolveWebviewView called');
      webviewView.webview.options = { enableScripts: true };
      webview = webviewView.webview;
      if (currentReport) {
        webview.html = getDashboardHtml(currentReport);
      }
      webviewView.webview.onDidReceiveMessage((msg) => {
        if (msg === 'refresh') { refresh(); }
      });
    },
  };
  context.subscriptions.push(
    vscode.window.registerWebviewViewProvider('agentCostMeter.dashboard', provider)
  );
  console.log('[Agent Cost Meter] WebviewViewProvider registered');

  // Commands
  context.subscriptions.push(
    vscode.commands.registerCommand('agentCostMeter.openDashboard', async () => {
      console.log('[Agent Cost Meter] openDashboard command');
      await vscode.commands.executeCommand('workbench.view.extension.agent-cost-meter');
      if (webview && currentReport) {
        webview.html = getDashboardHtml(currentReport);
      }
    }),
    vscode.commands.registerCommand('agentCostMeter.refresh', refresh)
  );

  // Initial scan + timer
  try {
    await refresh();
  } catch (e) {
    console.error('[Agent Cost Meter] Initial refresh failed:', e);
  }
  startTimer();

  // React to config changes
  context.subscriptions.push(vscode.workspace.onDidChangeConfiguration((e) => {
    if (e.affectsConfiguration('agentCostMeter')) {
      if (refreshTimer) { clearInterval(refreshTimer); }
      startTimer();
      refresh();
    }
  }));
  console.log('[Agent Cost Meter] Activation complete');
}

async function refresh() {
  const report = await runScan();
  currentReport = report;
  updateStatusBar(report);
  if (webview) {
    webview.html = getDashboardHtml(report);
  }
}

function startTimer() {
  const mins = getConfig().refreshIntervalMinutes;
  if (refreshTimer) { clearInterval(refreshTimer); }
  refreshTimer = setInterval(refresh, mins * 60 * 1000);
}

export function deactivate() {
  if (refreshTimer) { clearInterval(refreshTimer); }
}
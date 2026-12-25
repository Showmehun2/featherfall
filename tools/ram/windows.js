// What the browser costs in memory on real Windows, process by process.
//   node tools/ram/windows.js path\to\featherfall.exe [name=other.exe ...]
// With only a program built with `--features test-hooks`, it is measured once for each set
// of switches below. With named programs after it, those are compared instead.
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const NO_SPARE = 'SpareRendererForSitePerProcess';
const NET_INSIDE = '--enable-features=NetworkServiceInProcess2';
const VARIANTS = {
  now: {},
  'no spare renderer': { FEATHERFALL_TEST_OFF: NO_SPARE },
  'network inside': { FEATHERFALL_TEST_ARGS: NET_INSIDE },
  'no spare + network inside': { FEATHERFALL_TEST_OFF: NO_SPARE, FEATHERFALL_TEST_ARGS: NET_INSIDE },
  'gpu inside': { FEATHERFALL_TEST_ARGS: '--in-process-gpu' },
  'one raster thread': { FEATHERFALL_TEST_ARGS: '--num-raster-threads=1' },
  'one renderer': { FEATHERFALL_TEST_ARGS: '--renderer-process-limit=1' },
  'process per site': { FEATHERFALL_TEST_ARGS: '--process-per-site' },
  'low-end mode': { FEATHERFALL_TEST_ARGS: '--enable-low-end-device-mode' },
  'smaller script heap': { FEATHERFALL_TEST_ARGS: '--js-flags=--optimize-for-size,--max-semi-space-size=1' },
};
const PAGES = ['Feather', 'Bird', 'Sky', 'Star', 'Moon'].map((p) => `https://en.wikipedia.org/wiki/${p}`);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shell = (script) => execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8', maxBuffer: 16 << 20 }).trim();

// The program and everything it started, with what each has to itself.
function processes(root) {
  const all = JSON.parse(shell(`$m=@{}; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $m[[int]$_.IDProcess]=$_.WorkingSetPrivate };
    ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | ForEach-Object { @{ id=[int]$_.ProcessId; parent=[int]$_.ParentProcessId; name=$_.Name; line=$_.CommandLine; bytes=$m[[int]$_.ProcessId] } })`));
  const ours = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of all) if (!ours.has(p.id) && ours.has(p.parent) && /^(msedgewebview2|featherfall)/i.test(p.name)) { ours.add(p.id); grew = true; }
  }
  return all.filter((p) => ours.has(p.id)).map((p) => {
    const line = p.line || '';
    const type = /--type=([\w-]+)/.exec(line)?.[1] || (/^featherfall/i.test(p.name) ? 'featherfall' : 'browser');
    const sub = /--utility-sub-type=([\w.]+)/.exec(line)?.[1];
    return { type: sub ? `${type} ${sub.split('.').pop()}` : type, mb: (p.bytes || 0) / 1048576, line };
  });
}
const total = (list) => Math.round(list.reduce((t, p) => t + p.mb, 0));
function breakdown(list) {
  const by = {};
  for (const p of list) (by[p.type] ||= []).push(Math.round(p.mb));
  return Object.entries(by).map(([type, mb]) => `${type}: ${mb.join('+')}`).join(', ');
}
const window_ = (pid, how) => shell(`Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr h, int n);';
  [W.U]::ShowWindowAsync((Get-Process -Id ${pid}).MainWindowHandle, ${how}) | Out-Null`);

async function run(exe, env, data, steps) {
  // A fresh profile each time; the blocker's lists stay.
  fs.rmSync(path.join(data, 'Featherfall', 'web'), { recursive: true, force: true });
  const app = spawn(exe, PAGES, { env: { ...process.env, ...env, LOCALAPPDATA: data }, stdio: 'ignore' });
  const gone = new Promise((r) => app.on('exit', r));
  try {
    return await steps(app.pid);
  } finally {
    try { shell(`(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`); } catch {}
    await Promise.race([gone, sleep(15000)]);
    app.kill();
    await sleep(5000);
  }
}

async function measure(exe, env, data) {
  return run(exe, env, data, async (pid) => {
    const out = {};
    const take = (name) => { const list = processes(pid); out[name] = { mb: total(list), processes: list.length, breakdown: breakdown(list) }; return list; };
    await sleep(25000);
    const list = take('awake');
    out.line = list.find((p) => p.type === 'browser')?.line || '';
    await sleep(50000);
    take('asleep');
    window_(pid, 6); // minimize
    await sleep(25000);
    take('minimized');
    window_(pid, 9); // restore
    await sleep(8000);
    take('back');
    return out;
  });
}

(async () => {
  const [first, ...others] = process.argv.slice(2);
  const runs = others.length
    ? others.map((o) => { const [name, exe] = o.split('='); return [name, path.resolve(exe), {}]; })
    : Object.entries(VARIANTS).map(([name, env]) => [name, path.resolve(first), env]);
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-ram-'));
  // Once first, so that the lists are there and the engine is saved.
  await run(path.resolve(first), {}, data, () => sleep(60000));
  const results = {};
  for (const [name, exe, env] of runs) {
    const r = results[name] = await measure(exe, env, data);
    console.log(`\n== ${name}`);
    for (const step of ['awake', 'asleep', 'minimized', 'back']) console.log(`${step.padEnd(10)}${String(r[step].mb).padStart(5)} MB in ${r[step].processes}: ${r[step].breakdown}`);
  }
  // The switches the browser process really got, to see that they arrived.
  console.log(`\n${results[runs.at(-1)[0]].line}`);
  fs.writeFileSync('ram.json', JSON.stringify(results, null, 1));
})();

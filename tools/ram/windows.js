// What the browser costs in memory on real Windows, process by process: programs compared.
//   node tools/ram/windows.js name=path\to\featherfall.exe[@setting=value,...] ...
// Each gets the browser settings named after `@`, and is measured with each set of pages below.
// "MB" is what the processes have in memory to themselves, as Task Manager shows it; "held"
// is all they have asked Windows to keep, wherever it is now (memory, compressed or disk).
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const SETS = {
  wikipedia: ['Feather', 'Bird', 'Sky', 'Star', 'Moon'].map((p) => `https://en.wikipedia.org/wiki/${p}`),
  'busy sites': ['https://www.youtube.com/', 'https://www.instagram.com/', 'https://www.tiktok.com/', 'https://www.roblox.com/', 'https://en.wikipedia.org/wiki/Bird'],
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shell = (script) => execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8', maxBuffer: 16 << 20 }).trim();

// The program and everything it started, with what each has to itself.
function processes(root) {
  const all = JSON.parse(shell(`$m=@{}; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $m[[int]$_.IDProcess]=@($_.WorkingSetPrivate,$_.PrivateBytes) };
    ConvertTo-Json -Compress -Depth 3 @(Get-CimInstance Win32_Process | ForEach-Object { @{ id=[int]$_.ProcessId; parent=[int]$_.ParentProcessId; name=$_.Name; line=$_.CommandLine; bytes=$m[[int]$_.ProcessId][0]; held=$m[[int]$_.ProcessId][1] } })`));
  const ours = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of all) if (!ours.has(p.id) && ours.has(p.parent) && /^(msedgewebview2|featherfall)/i.test(p.name)) { ours.add(p.id); grew = true; }
  }
  return all.filter((p) => ours.has(p.id)).map((p) => {
    const line = p.line || '';
    const type = /--type=([\w-]+)/.exec(line)?.[1] || (/^featherfall/i.test(p.name) ? 'featherfall' : 'browser');
    const sub = /--utility-sub-type=([\w.]+)/.exec(line)?.[1];
    return { type: sub ? `${type} ${sub.split('.').pop()}` : type, mb: (p.bytes || 0) / 1048576, held: (p.held || 0) / 1048576, line };
  });
}
const total = (list, of = 'mb') => Math.round(list.reduce((t, p) => t + p[of], 0));
function breakdown(list, of = 'mb') {
  const by = {};
  for (const p of list) (by[p.type] ||= []).push(Math.round(p[of]));
  return Object.entries(by).map(([type, mb]) => `${type}: ${mb.join('+')}`).join(', ');
}
// The handle is taken while the window is up: minimized, it falls behind a hidden window the
// program also has, which would then be taken for the main one.
const handleOf = (pid) => shell(`(Get-Process -Id ${pid}).MainWindowHandle`);
const window_ = (handle, how) => shell(`Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr h, int n);';
  [W.U]::ShowWindowAsync([IntPtr]${handle}, ${how}) | Out-Null`);

async function run(exe, pages, data, steps, settings = {}) {
  // A fresh profile each time; the blocker's lists stay.
  fs.rmSync(path.join(data, 'Featherfall', 'web'), { recursive: true, force: true });
  fs.mkdirSync(path.join(data, 'Featherfall'), { recursive: true });
  fs.writeFileSync(path.join(data, 'Featherfall', 'saved.json'), JSON.stringify({ settings }));
  const app = spawn(exe, pages, { env: { ...process.env, LOCALAPPDATA: data }, stdio: 'ignore' });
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

async function measure(exe, pages, data, settings) {
  return run(exe, pages, data, async (pid) => {
    const out = {};
    const take = (name) => { const list = processes(pid); out[name] = { mb: total(list), held: total(list, 'held'), processes: list.length, breakdown: breakdown(list), heldBreakdown: breakdown(list, 'held') }; return list; };
    await sleep(25000);
    const list = take('awake');
    out.line = list.find((p) => p.type === 'browser')?.line || '';
    await sleep(50000);
    take('asleep');
    const handle = handleOf(pid);
    window_(handle, 6); // minimize
    await sleep(45000);
    take('minimized');
    window_(handle, 9); // restore
    await sleep(8000);
    take('back');
    return out;
  }, settings);
}

(async () => {
  const programs = process.argv.slice(2).map((arg) => {
    const at = arg.indexOf('='), [exe, set] = arg.slice(at + 1).split('@');
    const settings = (set ? set.split(',') : []).map((s) => { const [k, v] = s.split('='); return [k, JSON.parse(v)]; });
    return { name: arg.slice(0, at), exe: path.resolve(exe), settings: Object.fromEntries(settings) };
  });
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-ram-'));
  // Once first, so that the lists are there and the engine is saved.
  await run(programs[0].exe, SETS.wikipedia, data, () => sleep(60000));
  const results = {};
  let line = '';
  for (const [set, pages] of Object.entries(SETS)) {
    for (const { name, exe, settings } of programs) {
      const r = results[`${set}: ${name}`] = await measure(exe, pages, data, settings);
      line = r.line;
      console.log(`\n== ${set}: ${name}`);
      for (const step of ['awake', 'asleep', 'minimized', 'back']) console.log(`${step.padEnd(10)}${String(r[step].mb).padStart(5)} MB, ${String(r[step].held).padStart(5)} MB held, in ${r[step].processes}: ${r[step].breakdown}`);
    }
  }
  // The switches the browser process really got, to see that they arrived.
  console.log(`\n${line}`);
  fs.writeFileSync('ram.json', JSON.stringify(results, null, 1));
})();

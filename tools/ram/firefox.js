// What a browser holds on its home page, on real Windows, process by process: Firefox as it
// comes and with parts switched off, and Featherfall beside it.
//   node tools/ram/firefox.js path\to\featherfall.exe
// "MB" is what the processes have to themselves (Task Manager's number). For Firefox, its own
// memory report then says what is in each process.
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const net = require('net');
const os = require('os');
const path = require('path');

const ROUNDS = 3;
const SETTLE = 60000;
const PORT = 2828;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shell = (script) => execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8', maxBuffer: 64 << 20 }).trim();
const quiet = (script) => { try { shell(script); } catch {} };

// Nothing but the home page: no welcome, privacy notice, terms or default-browser question.
const QUIET = {
  'browser.aboutwelcome.enabled': false,
  'trailhead.firstrun.didSeeAboutWelcome': true,
  'browser.preonboarding.enabled': false,
  'termsofuse.bypassNotification': true,
  'datareporting.policy.dataSubmissionPolicyBypassNotification': true,
  'datareporting.policy.dataSubmissionEnabled': false,
  'toolkit.telemetry.reportingpolicy.firstRun': false,
  'startup.homepage_welcome_url': '',
  'startup.homepage_welcome_url.additional': '',
  'browser.startup.homepage_override.mstone': 'ignore',
  'browser.shell.checkDefaultBrowser': false,
  'browser.warnOnQuit': false,
  'remote.system-access-check.enabled': false,
  // As for someone in the United States, where the home page shows the most.
  'browser.search.region': 'US',
  'browser.region.update.enabled': false,
};

const FIREFOX = {
  'Firefox, home page as it comes': {},
  'Firefox, blank page instead': { 'browser.startup.page': 0 },
  'Firefox, home page with sponsored things, stories, weather and wallpapers off': {
    'browser.newtabpage.activity-stream.showSponsored': false,
    'browser.newtabpage.activity-stream.showSponsoredTopSites': false,
    'browser.newtabpage.activity-stream.feeds.section.topstories': false,
    'browser.newtabpage.activity-stream.showWeather': false,
    'browser.newtabpage.activity-stream.system.showWeather': false,
    'browser.newtabpage.activity-stream.newtabWallpapers.enabled': false,
  },
  'Firefox, home page, no spare processes': { 'dom.ipc.processPrelaunch.enabled': false },
};

function screen(name) {
  const file = path.resolve('ff-shots', `${name.replace(/[^a-z0-9]+/gi, '-')}.png`).replace(/'/g, "''");
  quiet(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height
$g=[System.Drawing.Graphics]::FromImage($i)
$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
$i.Save('${file}')`);
}

function processes(names) {
  const list = JSON.parse(shell(`$m=@{}; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $m[[int]$_.IDProcess]=@($_.WorkingSetPrivate,$_.PrivateBytes) };
    ConvertTo-Json -Compress -Depth 3 @(Get-CimInstance Win32_Process | Where-Object { $_.Name -match '${names}' } | ForEach-Object { @{ id=[int]$_.ProcessId; line=$_.CommandLine; bytes=$m[[int]$_.ProcessId][0]; held=$m[[int]$_.ProcessId][1] } })`) || '[]');
  return list.map((p) => ({ pid: p.id, line: p.line || '', mb: (p.bytes || 0) / 1048576, held: (p.held || 0) / 1048576 }));
}

// Firefox's remote protocol (Marionette): length, colon, JSON.
function marionette() {
  return new Promise((resolve, reject) => {
    const socket = net.connect(PORT, '127.0.0.1');
    const waiting = new Map();
    let data = Buffer.alloc(0), next = 0, greeted = false;
    const send = (name, params) => new Promise((ok, no) => {
      const id = ++next, text = JSON.stringify([0, id, name, params]);
      waiting.set(id, [ok, no]);
      socket.write(`${Buffer.byteLength(text)}:${text}`);
    });
    send.close = () => socket.destroy();
    socket.on('data', (chunk) => {
      data = Buffer.concat([data, chunk]);
      for (;;) {
        const colon = data.indexOf(':');
        if (colon < 0) return;
        const end = colon + 1 + Number(data.subarray(0, colon));
        if (data.length < end) return;
        const message = JSON.parse(data.subarray(colon + 1, end).toString());
        data = data.subarray(end);
        if (!greeted) { greeted = true; resolve(send); continue; }
        const [, id, error, result] = message;
        const done = waiting.get(id);
        waiting.delete(id);
        if (done) error ? done[1](new Error(error.message)) : done[0](result);
      }
    });
    socket.on('error', reject);
  });
}

// Run inside Firefox: its memory report, summed per process and top-level part.
const REPORT = `
const done = arguments[arguments.length - 1];
const manager = Cc['@mozilla.org/memory-reporter-manager;1'].getService(Ci.nsIMemoryReporterManager);
const parts = {}, heap = {}, told = {};
manager.getReports((process, where, kind, units, amount) => {
  if (units !== Ci.nsIMemoryReporter.UNITS_BYTES) return;
  if (where === 'heap-allocated') heap[process] = amount;
  if (!where.startsWith('explicit/')) return;
  const key = process + '|' + where.split('/')[1];
  parts[key] = (parts[key] || 0) + amount;
  if (kind === Ci.nsIMemoryReporter.KIND_HEAP) told[process] = (told[process] || 0) + amount;
}, null, () => {
  for (const p of Object.keys(heap)) parts[p + '|heap-unclassified'] = Math.max(0, heap[p] - (told[p] || 0));
  done(parts);
}, null, false);
`;

async function report() {
  const send = await marionette();
  try {
    await send('WebDriver:NewSession', {});
    await send('Marionette:SetContext', { value: 'chrome' });
    const answer = await send('WebDriver:ExecuteAsyncScript', { script: REPORT, args: [], scriptTimeout: 60000 });
    return answer.value;
  } finally {
    send.close();
  }
}

// { pid: { type, total, parts } } out of "type (pid N)|part": bytes.
function byProcess(sums) {
  const out = {};
  for (const [key, bytes] of Object.entries(sums || {})) {
    const [label, what] = key.split('|');
    const pid = Number(/\(pid (\d+)\)/.exec(label)?.[1] || 0);
    const type = label.replace(/\s*\(pid \d+\)/, '') || 'main';
    const p = (out[pid] ||= { type, total: 0, parts: {} });
    p.total += bytes / 1048576;
    p.parts[what] = (p.parts[what] || 0) + bytes / 1048576;
  }
  return out;
}

function firefoxExe() {
  const places = [process.env.ProgramFiles, process.env['ProgramFiles(x86)']].filter(Boolean).map((p) => path.join(p, 'Mozilla Firefox', 'firefox.exe'));
  if (!places.some((p) => fs.existsSync(p))) execFileSync('choco', ['install', 'firefox', '-y', '--no-progress'], { stdio: 'inherit' });
  return places.find((p) => fs.existsSync(p));
}

async function closeFirefox() {
  quiet('taskkill /IM firefox.exe');
  await sleep(10000);
  quiet('taskkill /F /IM firefox.exe');
  await sleep(4000);
}

const launch = (exe, profile) => spawn(exe, ['-profile', profile, '-no-remote', '-marionette', '-remote-allow-system-access'], { stdio: 'ignore', detached: true, env: { ...process.env, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS: '1' } });

async function firefox(exe, profile, shot) {
  launch(exe, profile);
  await sleep(SETTLE);
  if (shot) screen(shot);
  const list = processes('^(firefox|crashhelper)');
  let inside = {};
  try { inside = byProcess(await report()); } catch (e) { console.log(`no memory report: ${e.message}`); }
  await closeFirefox();
  return list.map((p) => {
    const child = p.line.includes('-contentproc');
    const known = child ? inside[p.pid] : inside[0];
    const last = p.line.trim().split(/\s+/).pop().replace(/"/g, '');
    const type = known?.type || (/crashhelper/i.test(p.line) ? 'crash helper' : child ? last : 'main');
    return { type, mb: p.mb, held: p.held, inside: known };
  });
}

async function featherfall(exe, data, shot) {
  fs.rmSync(path.join(data, 'Featherfall', 'web'), { recursive: true, force: true });
  const app = spawn(exe, [], { env: { ...process.env, LOCALAPPDATA: data }, stdio: 'ignore' });
  await sleep(SETTLE);
  if (shot) screen(shot);
  const list = processes('^(featherfall|msedgewebview2)');
  quiet(`(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`);
  await sleep(10000);
  app.kill();
  await sleep(4000);
  return list.map((p) => ({ type: /--type=([\w-]+)/.exec(p.line)?.[1] || (/featherfall\.exe/i.test(p.line) ? 'featherfall' : 'browser'), mb: p.mb, held: p.held }));
}

const sum = (list, of = 'mb') => Math.round(list.reduce((t, p) => t + p[of], 0));
const median = (runs) => [...runs].sort((a, b) => sum(a) - sum(b))[Math.floor(runs.length / 2)];
const top = (inside, n = 6) => !inside ? '' : `  [report ${Math.round(inside.total)}: ${Object.entries(inside.parts).sort((a, b) => b[1] - a[1]).slice(0, n).map(([what, mb]) => `${what} ${Math.round(mb)}`).join(', ')}]`;

(async () => {
  fs.mkdirSync('ff-shots', { recursive: true });
  const exe = firefoxExe();
  const version = /^Version=(.*)$/m.exec(fs.readFileSync(path.join(path.dirname(exe), 'application.ini'), 'utf8'))?.[1];
  console.log(`Firefox ${version}`);
  quiet('taskkill /F /IM firefox.exe');
  const ours = path.resolve(process.argv[2]);
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-home-'));
  const profiles = {};
  // Each profile is used once before it is measured: a brand-new one is busy setting itself up.
  for (const [name, prefs] of Object.entries(FIREFOX)) {
    const profile = (profiles[name] = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-profile-')));
    fs.writeFileSync(path.join(profile, 'user.js'), Object.entries({ ...QUIET, ...prefs }).map(([k, v]) => `user_pref(${JSON.stringify(k)}, ${JSON.stringify(v)});`).join('\n'));
    launch(exe, profile);
    await sleep(30000);
    await closeFirefox();
  }
  await featherfall(ours, data);
  const programs = [...Object.keys(FIREFOX), 'Featherfall, home page'];
  const runs = Object.fromEntries(programs.map((p) => [p, []]));
  for (let round = 0; round < ROUNDS; round++) {
    // Each round starts with another program: what is measured later tends to read higher.
    for (const name of [...programs.slice(round), ...programs.slice(0, round)]) {
      const shot = round === 0 ? name : null;
      const list = name in FIREFOX ? await firefox(exe, profiles[name], shot) : await featherfall(ours, data, shot);
      runs[name].push(list);
      console.log(`round ${round + 1}, ${name}: ${sum(list)} MB in ${list.length} processes`);
    }
  }
  const out = { version };
  for (const name of programs) {
    const list = median(runs[name]);
    out[name] = { mb: sum(list), held: sum(list, 'held'), all: runs[name].map((r) => sum(r)), processes: list };
    console.log(`\n== ${name}: ${sum(list)} MB (${runs[name].map((r) => sum(r)).join(', ')}), ${sum(list, 'held')} MB held, in ${list.length} processes`);
    for (const p of [...list].sort((a, b) => b.mb - a.mb)) console.log(`  ${p.type.padEnd(22)}${String(Math.round(p.mb)).padStart(4)} MB${top(p.inside)}`);
  }
  fs.writeFileSync('ff-ram.json', JSON.stringify(out, null, 1));
})().catch((e) => {
  // A measurement that breaks should not send a failure e-mail.
  console.error(e.stack || e);
  process.exit(0);
});

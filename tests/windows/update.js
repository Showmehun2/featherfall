// The whole update on real Windows: a running Featherfall finds a newer release, fetches its
// setup file, checks it, installs it and starts again with the open page.
//   node tests/windows/update.js path\to\featherfall.exe path\to\FeatherfallSetup.exe [folder-for-pictures]
// The program is a build with `--features test-hooks`, which looks for releases only at the
// server named here. Needs `playwright-core`. It installs into the real
// %LOCALAPPDATA%\Programs\Featherfall and removes it again: meant for a build machine.
const { chromium } = require('playwright-core');
const { spawn, execFileSync } = require('child_process');
const assert = require('assert');
const crypto = require('crypto');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');

const exe = path.resolve(process.argv[2]);
const setup = fs.readFileSync(path.resolve(process.argv[3]));
const out = path.resolve(process.argv[4] || 'update-out');
const PORT = 9335;
const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-update-'));
const installed = path.join(process.env.LOCALAPPDATA, 'Programs', 'Featherfall');
const good = `sha256:${crypto.createHash('sha256').update(setup).digest('hex')}`;
fs.mkdirSync(out, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const powershell = (script) => execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8' }).trim();
async function until(what, fn, ms = 30000) {
  const end = Date.now() + ms;
  let last;
  for (;;) {
    try { const v = await fn(); if (v) return v; } catch (e) { last = e; }
    if (Date.now() > end) throw new Error(`gave up waiting for ${what}${last ? ': ' + last.message : ''}`);
    await sleep(500);
  }
}

// GitHub as far as the browser sees it: the newest release, and its file behind a redirect.
let digest = `sha256:${'0'.repeat(64)}`;
const asked = [];
const server = http.createServer((req, res) => {
  asked.push(req.url);
  if (req.url === '/latest.json') {
    return res.end(JSON.stringify({ tag_name: 'v99.0.0', assets: [{ name: 'FeatherfallSetup.exe', size: setup.length, digest }] }));
  }
  if (req.url === '/download/v99.0.0/FeatherfallSetup.exe') {
    res.writeHead(302, { Location: '/elsewhere' });
    return res.end();
  }
  if (req.url === '/elsewhere') {
    res.writeHead(200, { 'Content-Length': setup.length });
    return res.end(setup);
  }
  if (req.url === '/page') {
    res.writeHead(200, { 'Content-Type': 'text/html' });
    return res.end('<title>Kept over the update</title><h1>Kept over the update</h1>');
  }
  res.writeHead(404);
  res.end();
});

let base, app, browser, ui;

async function start(open) {
  app = spawn(exe, open, {
    env: { ...process.env, LOCALAPPDATA: data, FEATHERFALL_TEST_PORT: String(PORT), FEATHERFALL_TEST_RELEASE: base },
    stdio: 'inherit',
  });
  app.gone = new Promise((r) => app.on('exit', r));
  browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`), 60000);
  ui = await until('the browser\'s own page', async () => {
    for (const p of browser.contexts().flatMap((c) => c.pages())) {
      if (await p.evaluate(() => !!window.ff).catch(() => false)) return p;
    }
  });
  await ui.evaluate(() => {
    const apply = window.ff.apply;
    window.ff.apply = (s) => { window.__state = s; apply(s); };
  });
}

const say = (cmd, arg = '') => ui.evaluate((m) => window.ipc.postMessage(m), JSON.stringify([cmd, arg]));
const state = (what, test) => until(what, async () => {
  const s = await ui.evaluate(() => window.__state);
  return s && test(s) && s;
});

async function close() {
  powershell(`(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`);
  await Promise.race([app.gone, sleep(20000)]);
  app.kill();
  await browser.close().catch(() => {});
  await sleep(3000);
}

// The installed program, if it runs: its command line.
const running = () => powershell(`Get-CimInstance Win32_Process -Filter "Name='featherfall.exe'" | Where-Object { $_.ExecutablePath -eq '${installed}\\featherfall.exe' } | ForEach-Object { $_.CommandLine }`);

(async () => {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${server.address().port}`;
  assert(!fs.existsSync(path.join(installed, 'featherfall.exe')), 'nothing is installed to begin with');
  try {
    // A file that is not the one the release names is thrown away.
    await start([`${base}/page`]);
    await state('the newer version', (s) => s.update === '99.0.0' && s.updateState === 'ready');
    await say('panel', 'update');
    await sleep(1500);
    await ui.screenshot({ path: path.join(out, 'update.png') });
    await say('getupdate');
    await state('the wrong file to be refused', (s) => s.updateState === 'failed');
    assert(asked.includes('/elsewhere'), 'the file was fetched, through the redirect');
    assert.strictEqual(app.exitCode, null, 'the browser stays open');
    assert(!fs.existsSync(path.join(installed, 'featherfall.exe')), 'nothing was installed');
    console.log('PASS a setup file that does not match is not run');
    await close();

    // The right one is installed, and the new program starts with the open page.
    digest = good;
    await start([]);
    await state('the newer version again', (s) => s.update === '99.0.0');
    await say('go', `${base}/page`);
    await until('the page', () => asked.filter((u) => u === '/page').length >= 2);
    await sleep(2000);
    const pages = asked.filter((u) => u === '/page').length;
    await say('getupdate');
    const code = await Promise.race([app.gone, sleep(60000).then(() => 'still running')]);
    assert.strictEqual(code, 0, 'the old browser ends by itself');
    const line = await until('the new browser', () => running(), 120000);
    assert(line.includes('--updated'), line);
    await until('the open page to be back', () => asked.filter((u) => u === '/page').length > pages, 60000);
    await sleep(5000);
    assert(running(), 'and it stays');
    console.log('PASS the setup installs the update and starts the browser again, with its page');
  } finally {
    await browser?.close().catch(() => {});
    app?.kill();
    powershell('Get-Process featherfall -ErrorAction SilentlyContinue | Stop-Process -Force');
    await sleep(4000);
    const remove = path.join(installed, 'unins000.exe');
    if (fs.existsSync(remove)) execFileSync(remove, ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART']);
    server.close();
  }
})().catch((e) => {
  console.error(`FAIL ${e.stack || e}`);
  process.exit(1);
});

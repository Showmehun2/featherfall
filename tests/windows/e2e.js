// Starts the real program on Windows and drives it over WebView2's remote debugging.
// Needs a build with `--features test-hooks` and the `playwright-core` package.
//   node tests/windows/e2e.js path\to\featherfall.exe [folder-for-pictures]
const { chromium } = require('playwright-core');
const { spawn, execFileSync } = require('child_process');
const http = require('http');
const fs = require('fs');
const os = require('os');
const path = require('path');
const assert = require('assert');

const exe = path.resolve(process.argv[2]);
const out = path.resolve(process.argv[3] || 'e2e-out');
const PORT = 9333;
const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-e2e-'));
fs.mkdirSync(out, { recursive: true });

const sleep = ms => new Promise(r => setTimeout(r, ms));
const lines = [];
const note = text => { lines.push(text); console.log(text); };

async function until(what, fn, ms = 20000) {
  const end = Date.now() + ms;
  let last;
  for (;;) {
    try { const v = await fn(); if (v) return v; } catch (e) { last = e; }
    if (Date.now() > end) throw new Error(`gave up waiting for ${what}${last ? ': ' + last.message : ''}`);
    await sleep(300);
  }
}

// A page that asks for two well-known trackers, itself and from a frame of another origin,
// and calls home once a second (so that a sleeping tab can be told from a waking one).
const seen = [];
const pings = {};
let base;
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  seen.push({ path: url.pathname, search: url.search, headers: req.headers });
  if (url.pathname === '/ping') {
    const id = url.searchParams.get('id');
    pings[id] = (pings[id] || 0) + 1;
    return res.writeHead(204, { 'cache-control': 'no-store' }).end();
  }
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
  if (url.pathname === '/frame') {
    return res.end('<script src="https://www.googletagmanager.com/gtm.js?id=frame"></script>frame');
  }
  if (url.pathname === '/plain') return res.end('<title>plain</title>plain');
  const id = (url.searchParams.get('id') || '0').replace(/\W/g, '');
  const other = base.replace('127.0.0.1', 'localhost');
  res.end(`<!doctype html><title>Test ${id}</title><h1>Test page ${id}</h1>
<script>window.loaded={};
for (const [name, src] of [['ga','https://www.google-analytics.com/analytics.js'],
    ['ads','https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js']]) {
  const s = document.createElement('script'); s.src = src;
  s.onload = () => loaded[name] = 'loaded'; s.onerror = () => loaded[name] = 'failed';
  document.head.append(s);
}
setInterval(() => fetch('/ping?id=${id}').catch(() => {}), 1000);</script>
<iframe src="${other}/frame"></iframe>`);
});

let app, browser, ui;

function powershell(script) {
  return execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8' }).trim();
}

function screen(name) {
  const file = path.join(out, `${name}.png`).replace(/'/g, "''");
  powershell(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height
$g=[System.Drawing.Graphics]::FromImage($i)
$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
$i.Save('${file}')`);
}

const pages = () => browser.contexts().flatMap(c => c.pages());

async function start() {
  app = spawn(exe, [], {
    env: { ...process.env, LOCALAPPDATA: data, FEATHERFALL_TEST_PORT: String(PORT) },
    stdio: 'inherit',
  });
  app.gone = new Promise(r => app.on('exit', code => r(code)));
  browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`), 60000);
  ui = await until('the browser\'s own page', async () => {
    for (const p of pages()) {
      if (await p.evaluate(() => !!window.ff).catch(() => false)) return p;
    }
  });
  await ui.evaluate(() => {
    const apply = window.ff.apply;
    window.ff.apply = s => { window.__state = s; apply(s); };
  });
  await until('the first state', state);
}

const state = () => ui.evaluate(() => window.__state);
const say = (cmd, arg = '') => ui.evaluate(m => window.ipc.postMessage(m), JSON.stringify([cmd, String(arg)]));
const current = s => s.tabs.find(t => t.current);
const stateWhere = (what, test, ms) => until(what, async () => { const s = await state(); return s && test(s) && s; }, ms);

// The page view showing an address that contains `part`.
const view = part => until(`a page at ${part}`, async () => {
  for (const p of pages()) if (p !== ui && p.url().includes(part)) return p;
});

async function open(address, part) {
  await say('go', address);
  const page = await view(part);
  await page.waitForLoadState('load').catch(() => {});
  return page;
}

async function stop() {
  if (!app || app.exitCode !== null) return app?.exitCode;
  powershell(`(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`);
  const code = await Promise.race([app.gone, sleep(20000).then(() => 'still running')]);
  if (code === 'still running') app.kill();
  await browser.close().catch(() => {});
  await sleep(3000);
  return code;
}

const results = [];
async function check(name, fn) {
  try {
    await fn();
    results.push([name, true]);
    note(`PASS ${name}`);
  } catch (e) {
    results.push([name, false]);
    note(`FAIL ${name}: ${e.message.split('\n')[0]}`);
    try { screen(`fail-${results.length}`); } catch {}
  }
}

(async () => {
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${server.address().port}`;
  await start();
  // The filter lists download in the background; the built-in rules work at once.
  await sleep(8000);

  await check('starts with one tab on the home sky', async () => {
    const s = await state();
    assert.strictEqual(s.tabs.length, 1);
    assert.strictEqual(s.page, false);
    screen('home');
  });

  await check('a shortcut is added with the Add planet', async () => {
    await ui.getByRole('button', { name: 'Add a site' }).click({ force: true });
    await ui.fill('#newsite', 'github.com');
    await ui.press('#newsite', 'Enter');
    await stateWhere('the shortcut', s => s.shortcuts.includes('github.com'));
    await stateWhere('its icon', s => s.icons['github.com']?.startsWith('data:image/'))
      .catch(() => note('  note: no icon arrived for github.com'));
    await sleep(2000);
    screen('shortcut');
  });

  let page;
  await check('the search cloud opens a page', async () => {
    await ui.fill('#where', `${base}/?id=1`);
    await ui.press('#where', 'Enter');
    page = await view('id=1');
    await stateWhere('the page to show', s => s.page);
    await sleep(3000);
    screen('page');
  });

  await check('do-not-track headers and properties are sent', async () => {
    const doc = seen.find(r => r.path === '/' && r.search === '?id=1');
    assert.strictEqual(doc.headers.dnt, '1', 'DNT on the page');
    assert.strictEqual(doc.headers['sec-gpc'], '1', 'Sec-GPC on the page');
    assert.strictEqual(await page.evaluate(() => navigator.globalPrivacyControl), true);
  });

  await check('the blocker stops trackers and counts them', async () => {
    await until('both scripts to fail', () => page.evaluate(() => loaded.ga === 'failed' && loaded.ads === 'failed'));
    const s = await stateWhere('the count', s => s.blocked >= 2);
    note(`  blocked on the test page: ${s.blocked}`);
  });

  await check('the blocker also sees requests from a frame of another origin', async () => {
    const s = await state();
    assert(s.blocked >= 3, `only ${s.blocked} blocked: the frame's tracker was not stopped`);
  });

  await check('with the blocker off nothing is counted', async () => {
    await say('set:blocker', 'false');
    await say('reload');
    await sleep(6000);
    assert.strictEqual((await state()).blocked, 0);
    await say('set:blocker', 'true');
  });

  await check('tracking additions are cut off links', async () => {
    await open(`${base}/plain?a=1&utm_source=x&fbclid=y`, '/plain?a=1');
    await sleep(2000);
    assert.strictEqual((await state()).url, `${base}/plain?a=1`);
  });

  await check('H.264 video and AAC sound can play', async () => {
    const p = await view('/plain');
    const can = await p.evaluate(() => ({
      h264: document.createElement('video').canPlayType('video/mp4; codecs="avc1.42E01E"'),
      aac: document.createElement('audio').canPlayType('audio/mp4; codecs="mp4a.40.2"'),
      mse: MediaSource.isTypeSupported('video/mp4; codecs="avc1.42E01E,mp4a.40.2"'),
    }));
    note(`  canPlayType: ${JSON.stringify(can)}`);
    assert(can.h264 && can.aac && can.mse, JSON.stringify(can));
  });

  await check('a private tab does not share cookies', async () => {
    const normal = await view('/plain');
    await normal.evaluate(() => document.cookie = 'who=normal; max-age=600');
    await say('private');
    await stateWhere('a private tab', s => current(s).private);
    const hidden = await open(`${base}/plain?private`, '?private');
    assert.strictEqual(await hidden.evaluate(() => document.cookie), '');
    await hidden.evaluate(() => document.cookie = 'who=private; max-age=600');
    assert.strictEqual(await normal.evaluate(() => document.cookie), 'who=normal');
    await sleep(2000);
    screen('private');
    const saved = fs.readFileSync(path.join(data, 'Featherfall', 'saved.json'), 'utf8');
    assert(!saved.includes('?private'), 'the private address was saved');
    await say('close');
    await stateWhere('the private tab to close', s => s.tabs.length === 1);
  });

  await check('five tabs open', async () => {
    await open(`${base}/?id=10`, 'id=10');
    for (let id = 11; id <= 14; id++) {
      await say('new');
      await stateWhere('a new tab', s => current(s).host === '');
      await open(`${base}/?id=${id}`, `id=${id}`);
      await sleep(1500);
    }
    const s = await stateWhere('five titles', s => s.tabs.length === 5 && s.tabs.every(t => t.title.startsWith('Test ')));
    assert.strictEqual(s.tabs.length, 5);
    screen('five-tabs');
  });

  await check('unseen tabs fall asleep and really stop', async () => {
    const s = await stateWhere('four sleeping tabs', s => s.tabs.filter(t => t.asleep).length === 4, 60000);
    assert(!current(s).asleep);
    await sleep(3000);
    const before = { ...pings };
    await sleep(10000);
    const beats = [10, 11, 12, 13, 14].map(id => pings[id] - before[id]);
    note(`  calls home in 10 s (four hidden tabs, then the one shown): ${beats.join(' ')}`);
    screen('asleep');
    assert(beats.slice(0, 4).every(n => n <= 1), 'a sleeping tab kept running');
    assert(beats[4] >= 5, 'the tab shown stopped too');
  });

  await check('a picked tab wakes', async () => {
    const first = (await state()).tabs[0];
    await ui.locator('.tab').first().click({ position: { x: 10, y: 10 } });
    await stateWhere('the first tab', s => current(s).id === first.id && !current(s).asleep);
    const before = pings[10];
    await until('it to call home again', () => pings[10] >= before + 3, 10000);
  });

  await check('memory is shown', async () => {
    const s = await stateWhere('a number', s => s.memory > 0);
    note(`  the browser's own memory number with 5 tabs: ${s.memory} MB`);
  });

  await check('menus and themes can be clicked', async () => {
    await say('home');
    await ui.getByRole('button', { name: 'Menu' }).click();
    await ui.locator('[data-do="panel:theme"]').click();
    await ui.locator('[data-do="set:theme:aurora"]').click();
    await stateWhere('the theme', s => s.settings.theme === 'aurora');
    await sleep(1000);
    screen('theme');
    await say('panel', '');
  });

  await check('the window closes cleanly', async () => {
    assert.strictEqual(await stop(), 0);
  });

  await check('settings and shortcuts are there again after a restart', async () => {
    await start();
    const s = await state();
    assert(s.shortcuts.includes('github.com'));
    assert.strictEqual(s.settings.theme, 'aurora');
  });

  await check('closing the last tab with "forget on close" ends cleanly', async () => {
    await say('set:clear_on_close', 'true');
    await open(`${base}/plain`, '/plain');
    await say('close');
    const code = await Promise.race([app.gone, sleep(20000).then(() => 'still running')]);
    assert.strictEqual(code, 0);
  });

  await stop();
  server.close();
  const failed = results.filter(r => !r[1]).length;
  note(`${results.length - failed} passed, ${failed} failed`);
  fs.writeFileSync(path.join(out, 'result.txt'), lines.join('\n') + '\n');
  process.exit(failed ? 1 : 0);
})().catch(async e => {
  console.error(e);
  try { screen('crash'); } catch {}
  note(`stopped: ${e.message}`);
  fs.writeFileSync(path.join(out, 'result.txt'), lines.join('\n') + '\n');
  app?.kill();
  process.exit(1);
});

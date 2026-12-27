// Starts the real program on Windows and drives it over WebView2's remote debugging.
// Needs a build with `--features test-hooks` and the `playwright-core` package.
//   node tests/windows/e2e.js path\to\featherfall.exe [folder-for-pictures]
const { chromium } = require('playwright-core');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const assert = require('assert');
const http = require('http');

const exe = path.resolve(process.argv[2]);
const out = path.resolve(process.argv[3] || 'e2e-out');
const PORT = 9333;
const { site } = require('./site');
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

const { server, seen, pings } = site();
let base;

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

// A Firefox of our own for the import: one profile with two cookies, a page and a bookmark.
const roaming = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-roaming-'));
function fakeFirefox() {
  const root = path.join(roaming, 'Mozilla', 'Firefox'), profile = path.join(root, 'Profiles', 'one');
  fs.mkdirSync(profile, { recursive: true });
  fs.writeFileSync(path.join(root, 'profiles.ini'), '[Profile0]\nName=one\nIsRelative=1\nPath=Profiles/one\nDefault=1\n');
  execFileSync('python', ['-c', `
import sqlite3, sys, time
folder, later = sys.argv[1], int(time.time()) + 3600
db = sqlite3.connect(folder + '/cookies.sqlite')
db.execute('CREATE TABLE moz_cookies (originAttributes, name, value, host, path, expiry, lastAccessed, isSecure, isHttpOnly, sameSite)')
db.execute("INSERT INTO moz_cookies VALUES ('', 'under', 'domain', '.ff-fox.invalid', '/', ?, 1, 0, 0, 0)", (later,))
db.execute("INSERT INTO moz_cookies VALUES ('', 'only', 'host', 'ff-fox.invalid', '/', ?, 1, 0, 0, 0)", (later,))
db.commit()
db = sqlite3.connect(folder + '/places.sqlite')
db.execute('CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url, title, hidden, last_visit_date)')
db.execute('CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type, fk, title, dateAdded)')
db.execute("INSERT INTO moz_places VALUES (1, 'https://fox-history.invalid/', 'Old page', 0, 5)")
db.execute("INSERT INTO moz_places VALUES (2, 'https://fox-mark.invalid/', 'Marked', 0, NULL)")
db.execute("INSERT INTO moz_bookmarks VALUES (1, 1, 2, 'Fox mark', 1)")
db.commit()
`, profile]);
  // And a Chrome, whose history, bookmarks and (once its own key is unsealed) cookies come
  // over. The key is sealed the way Windows itself would: with this account's own DPAPI
  // secret, which is the only one Featherfall can ever read back.
  const userData = path.join(data, 'Google', 'Chrome', 'User Data');
  const chrome = path.join(userData, 'Default');
  fs.mkdirSync(chrome, { recursive: true });
  fs.writeFileSync(path.join(chrome, 'Bookmarks'), JSON.stringify({ roots: { bookmark_bar: { type: 'folder', children: [{ type: 'url', name: 'Chrome mark', url: 'https://chrome-mark.invalid/' }] } } }));
  const key = require('crypto').randomBytes(32);
  const sealed = Buffer.from(powershell(`Add-Type -AssemblyName System.Security
$k=[Convert]::FromBase64String('${key.toString('base64')}')
$p=[System.Security.Cryptography.ProtectedData]::Protect($k,$null,[System.Security.Cryptography.DataProtectionScope]::CurrentUser)
[Convert]::ToBase64String($p)`), 'base64');
  fs.writeFileSync(path.join(userData, 'Local State'), JSON.stringify({
    os_crypt: { encrypted_key: Buffer.concat([Buffer.from('DPAPI'), sealed]).toString('base64') },
  }));
  const sealCookie = value => {
    const nonce = require('crypto').randomBytes(12);
    const cipher = require('crypto').createCipheriv('aes-256-gcm', key, nonce);
    const sealed = Buffer.concat([cipher.update(value), cipher.final(), cipher.getAuthTag()]);
    return Buffer.concat([Buffer.from('v10'), nonce, sealed]);
  };
  execFileSync('python', ['-c', `
import sqlite3, sys, time
folder, later = sys.argv[1], int(time.time() * 1_000_000) + 11_644_473_600_000_000 + 3_600_000_000
db = sqlite3.connect(folder + '/History')
db.execute('CREATE TABLE urls (url, title, hidden, last_visit_time)')
db.execute("INSERT INTO urls VALUES ('https://chrome-history.invalid/', 'Seen in Chrome', 0, 1)")
db.commit()
db = sqlite3.connect(folder + '/Cookies')
db.execute('CREATE TABLE cookies (host_key, name, path, expires_utc, is_secure, is_httponly, samesite, encrypted_value, last_access_utc)')
db.execute("INSERT INTO cookies VALUES ('.ff-chrome.invalid', 'csid', '/', ?, 0, 0, -1, ?, 1)",
           (later, sys.stdin.buffer.read()))
db.commit()
`, chrome], { input: sealCookie('chromecookie') });
}

const pages = () => browser.contexts().flatMap(c => c.pages());

// One rule of our own, so that what our blocker does shows apart from what WebView2's own
// tracking prevention already stops. A list this new is not downloaded over.
fs.mkdirSync(path.join(data, 'Featherfall', 'lists'), { recursive: true });
fs.writeFileSync(path.join(data, 'Featherfall', 'lists', 'easylist.txt'), '/ff-tracker.js\n');

async function start() {
  app = spawn(exe, [], {
    env: { ...process.env, LOCALAPPDATA: data, APPDATA: roaming, FEATHERFALL_TEST_PORT: String(PORT) },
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
    // Icons come on their own, only when the set of them changes.
    const icons = window.ff.icons;
    window.ff.icons = m => { window.__icons = m; icons?.(m); };
  });
  await until('the first state', state);
  // Playwright takes downloads over when it connects; give them back to the program.
  const cdp = await browser.newBrowserCDPSession();
  await cdp.send('Browser.setDownloadBehavior', { behavior: 'default' });
  await cdp.detach();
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

// Back to a single tab, whatever a check left behind.
async function oneTab() {
  for (;;) {
    const s = await state();
    if (s.tabs.length === 1) return;
    await say('close', s.tabs[s.tabs.length - 1].id);
    await stateWhere('a tab to close', n => n.tabs.length < s.tabs.length);
  }
}

// Real key presses (Ctrl with one key, virtual key codes), held as long as a person's
// finger would: they go through the browser's own key handling.
const ctrl = code => powershell(`Add-Type -Namespace ff -Name keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k,byte s,int f,int e);'
[ff.keys]::keybd_event(0x11,0,0,0); Start-Sleep -Milliseconds 100
[ff.keys]::keybd_event(${code},0,0,0); Start-Sleep -Milliseconds 300
[ff.keys]::keybd_event(${code},0,2,0); [ff.keys]::keybd_event(0x11,0,2,0)`);

// A real click in the middle of the screen, so that Windows gives that view the keyboard.
const click = (across = 3, down = 0) => powershell(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -Namespace ff -Name mouse -MemberDefinition '[DllImport("user32.dll")] public static extern void mouse_event(int f,int x,int y,int d,int e);'
$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[System.Windows.Forms.Cursor]::Position=New-Object System.Drawing.Point ([int]($b.Width/${across})),([int](${down || '$b.Height*0.7'}))
[ff.mouse]::mouse_event(2,0,0,0,0); [ff.mouse]::mouse_event(4,0,0,0,0)`);

const downloadsDir = path.join(process.env.USERPROFILE || os.homedir(), 'Downloads');

const results = [];
async function check(name, fn) {
  try {
    await fn();
    results.push([name, true]);
    note(`PASS ${name}`);
  } catch (e) {
    results.push([name, false]);
    note(`FAIL ${name}: ${e.message.split('\n')[0]}`);
    if (e.stderr) note(`  ${String(e.stderr).trim().split('\n').slice(0, 3).join(' ')}`);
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
    // A fresh install: no shortcuts yet, and Google to search with.
    assert.deepStrictEqual(s.shortcuts, []);
    assert.strictEqual(s.settings.search, 'google');
    screen('home');
  });

  await check('a shortcut is added with the Add planet', async () => {
    await ui.getByRole('button', { name: 'Add a site' }).click({ force: true });
    await ui.fill('#newsite', 'github.com');
    await ui.press('#newsite', 'Enter');
    await stateWhere('the shortcut', s => s.shortcuts.includes('github.com'));
    await until('its icon', () => ui.evaluate(() => window.__icons?.['github.com']?.startsWith('data:image/')))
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

  await check('websites are told the language of the browser, not of Windows', async () => {
    const doc = seen.find(r => r.path === '/' && r.search === '?id=1');
    assert(doc.headers['accept-language'].startsWith('en-US'), doc.headers['accept-language']);
    assert.strictEqual(await page.evaluate(() => navigator.language), 'en-US');
  });

  await check('colourblind mode filters a page, and can be taken off', async () => {
    const filter = () => page.evaluate(() => getComputedStyle(document.documentElement).filter);
    await say('set:colorblind', 'true');
    await until('the filter', async () => (await filter()).includes('featherfall-colours'));
    screen('colourblind');
    await say('set:colorblind', 'false');
    await until('no filter', async () => (await filter()) === 'none');
  });

  await check('the window is moved and sized without a title bar', async () => {
    await say('window', 'max');
    await stateWhere('maximized', s => s.maximized === true);
    await sleep(1000);
    screen('maximized');
    await say('window', 'max');
    await stateWhere('restored', s => s.maximized === false);
  });

  const trackers = () => seen.filter(r => r.path === '/ff-tracker.js').length;

  await check('the blocker stops a listed file and counts it', async () => {
    await until('it to fail', () => page.evaluate(() => loaded.own === 'failed'));
    const s = await stateWhere('the count', s => s.blocked >= 1);
    note(`  blocked on the test page: ${s.blocked}`);
    const wellKnown = await page.evaluate(() => `${loaded.ga} ${loaded.ads}`);
    note(`  Google Analytics and ads with the blocker on: ${wellKnown}`);
    assert.strictEqual(wellKnown, 'failed failed');
  });

  await check('the blocker also sees requests from a frame of another origin', async () => {
    await sleep(2000);
    assert.strictEqual(trackers(), 0, 'the listed file reached the server');
    assert((await state()).blocked >= 2, 'the frame\'s request was not counted');
  });

  await check('with the blocker off nothing is counted', async () => {
    // Why the two well-known trackers fail or load without our blocker: the engine says.
    const failed = request => {
      if (/google-analytics|googlesyndication/.test(request.url())) {
        note(`  blocker off, ${new URL(request.url()).host}: ${request.failure()?.errorText}`);
      }
    };
    page.on('requestfailed', failed);
    await say('set:blocker', 'false');
    await say('set:trackers', 'false');
    await say('reload');
    await sleep(6000);
    assert.strictEqual((await state()).blocked, 0);
    assert(trackers() >= 1, 'the file was still stopped');
    note(`  Google Analytics and ads with the blocker off: ${await page.evaluate(() => `${loaded.ga} ${loaded.ads}`)}`);
  });

  await check('with strict tracking protection off too, the engine lets them load', async () => {
    await say('set:strict_tracking', 'false');
    await say('reload');
    await sleep(6000);
    const got = await page.evaluate(() => `${loaded.ga} ${loaded.ads}`);
    note(`  Google Analytics and ads with both off: ${got}`);
    await say('set:strict_tracking', 'true');
    await say('set:blocker', 'true');
    await say('set:trackers', 'true');
    assert.strictEqual(got, 'loaded loaded');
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

  await check('a sign-in popup keeps its opener and closes itself; an unasked one is refused', async () => {
    const opener = await open(`${base}/opener`, '/opener');
    await sleep(2000);
    assert.strictEqual((await state()).tabs.length, 1, 'a window opened without a click');
    await opener.click('button');
    await stateWhere('the popup tab', s => s.tabs.length === 2 && current(s).title === 'popup');
    screen('popup');
    await until('the message to the opener', () => opener.evaluate(() => got.includes('signed in')));
    await stateWhere('window.close() to close the tab', s => s.tabs.length === 1);
  });
  await oneTab();

  await check('a popup that never loads stays about:blank, not the address asked for', async () => {
    const opener = await open(`${base}/opener?nothing`, '?nothing');
    await opener.click('#nothing');
    await stateWhere('the popup tab', s => s.tabs.length === 2);
    await sleep(2000);
    assert.strictEqual((await state()).url, 'about:blank');
  });
  await oneTab();

  await check('a download is listed with its progress and can be cancelled', async () => {
    const p = await open(`${base}/opener?dl`, '?dl');
    await p.click('#small');
    await say('panel', 'downloads');
    await stateWhere('the small file', s => s.downloads.some(d => d.name.startsWith('ff-small') && d.state === 'done'));
    await p.click('#slow');
    const slow = s => s.downloads.find(d => d.name.startsWith('ff-slow'));
    const first = slow(await stateWhere('the slow file', s => slow(s)?.state === 'running' && slow(s).received > 0));
    assert.strictEqual(first.total, 6553600);
    await stateWhere('progress', s => slow(s).received > first.received);
    screen('downloads');
    await say('dl', `cancel:${first.id}`);
    await stateWhere('cancelled', s => slow(s).state === 'cancelled');
    const file = fs.readdirSync(downloadsDir).find(f => /^ff-small.*\.txt$/.test(f));
    assert.strictEqual(fs.readFileSync(path.join(downloadsDir, file), 'utf8'), 'hello');
    // Nothing is opened by itself.
    assert.strictEqual(powershell('@(Get-Process notepad -ErrorAction SilentlyContinue).Count'), '0');
    await say('dl', 'clear');
    await stateWhere('an empty list', s => s.downloads.length === 0);
    await say('panel', '');
  });

  await check('find on the page opens', async () => {
    const p = await view('?dl');
    await say('find');
    await sleep(2000);
    screen('find');
    await p.keyboard.press('Escape');
  });

  await check('zoom changes the page and is remembered for the site', async () => {
    const p = await view('?dl');
    const ratio = () => p.evaluate(() => devicePixelRatio);
    const before = await ratio();
    await say('zoom_in');
    await until('a larger page', async () => (await ratio()) > before);
    const sites = () => fs.readFileSync(path.join(data, 'Featherfall', 'sites.json'), 'utf8');
    assert(sites().includes(new URL(base).host), sites());
    await say('zoom_reset');
    await until('the normal size', async () => (await ratio()) === before);
  });

  await check('real key presses work from a page: Ctrl+T, Ctrl+W, Ctrl++ and Ctrl+0', async () => {
    // A page of its own, with nothing of WebView2's (find bar, download list) open over it.
    await say('new');
    await stateWhere('a new tab', s => current(s).host === '');
    const p = await open(`${base}/plain?keys`, '?keys');
    await sleep(2000);
    click();
    await sleep(500);
    screen('keys');
    const ratio = () => p.evaluate(() => devicePixelRatio);
    const before = await ratio();
    ctrl(0x54);
    await stateWhere('Ctrl+T', s => s.tabs.length === 3);
    await sleep(1000);
    ctrl(0x57);
    await stateWhere('Ctrl+W', s => s.tabs.length === 2);
    await sleep(1000);
    click();
    await sleep(500);
    ctrl(0x6B);
    await until('Ctrl++ to zoom', async () => (await ratio()) > before);
    ctrl(0x30);
    await until('Ctrl+0', async () => (await ratio()) === before);
    // Away from the window and back, with no click: the page has the keyboard again.
    powershell(`Add-Type -Namespace ff -Name away -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h,int c);'
$h=(Get-Process -Id ${app.pid}).MainWindowHandle
$null=[ff.away]::ShowWindow($h,6); Start-Sleep 1; $null=[ff.away]::ShowWindow($h,9)
`);
    await sleep(1000);
    // Back by a click on the title bar, which gives no view the keyboard by itself.
    click(2, 10);
    await sleep(2000);
    for (const target of [p, ui]) {
      await target.evaluate(() => { window.typed = []; addEventListener('keydown', e => typed.push(e.key), true); });
    }
    powershell(`Add-Type -Namespace ff -Name letter -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k,byte s,int f,int e);'
[ff.letter]::keybd_event(0x41,0,0,0); Start-Sleep -Milliseconds 100; [ff.letter]::keybd_event(0x41,0,2,0)`);
    await sleep(1000);
    note(`  window in front after coming back: ${powershell(`Add-Type -Namespace ff -Name front -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();'
$h=[ff.front]::GetForegroundWindow(); (Get-Process | Where-Object MainWindowHandle -eq $h).ProcessName`)}`);
    note(`  after coming back, a letter reached the page: [${await p.evaluate(() => typed.join(' '))}], the bars: [${await ui.evaluate(() => typed.join(' '))}]`);
    ctrl(0x54);
    await stateWhere('Ctrl+T after coming back', s => s.tabs.length === 3);
  });
  await oneTab();

  await check('bookmarks are imported from a file', async () => {
    await say('importbookmarks', '<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><A HREF="https://example.org/imported">Imported one</A></DL>');
    await say('panel', 'bookmarks');
    await until('the bookmark in the list', async () => (await ui.textContent('#panel')).includes('Imported one'));
    screen('bookmarks');
    await say('panel', '');
  });

  await check('private pages are not in the history', async () => {
    await say('private');
    await stateWhere('a private tab', s => current(s).private);
    await open(`${base}/plain?secretpage`, 'secretpage');
    await sleep(2000);
    await say('close');
    await stateWhere('it to close', s => s.tabs.length === 1);
    await sleep(7000);
    const kept = fs.readFileSync(path.join(data, 'Featherfall', 'library.json'), 'utf8');
    assert(kept.includes('/opener'), 'a normal page is missing from history');
    assert(!kept.includes('secretpage'), 'a private page is in history');
  });
  await oneTab();

  await check('a second start hands its address and file to the running window', async () => {
    const file = path.join(data, 'handed page.html');
    fs.writeFileSync(file, '<title>from a file</title>file');
    const second = spawn(exe, [`${base}/plain?handed`, file], { env: { ...process.env, LOCALAPPDATA: data }, stdio: 'inherit' });
    const code = await Promise.race([new Promise(r => second.on('exit', r)), sleep(15000).then(() => 'still running')]);
    if (code === 'still running') second.kill();
    assert.strictEqual(code, 0);
    await view('?handed');
    await view('handed%20page.html');
    await stateWhere('two more tabs', s => s.tabs.length === 3);
  });
  await oneTab();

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

  // Whether they really stop is for sleep.js: a watched page is never suspended.
  await check('unseen tabs are put to sleep', async () => {
    const s = await stateWhere('four sleeping tabs', s => s.tabs.filter(t => t.asleep).length === 4, 60000);
    assert(!current(s).asleep);
    screen('asleep');
  });

  await check('a picked tab wakes', async () => {
    const first = (await state()).tabs[0];
    await ui.locator('.tab').first().click({ position: { x: 10, y: 10 }, force: true });
    await stateWhere('the first tab', s => current(s).id === first.id && !current(s).asleep);
  });

  await check('memory is shown', async () => {
    const s = await stateWhere('a number', s => s.memory > 0);
    note(`  the browser's own memory number with 5 tabs: ${s.memory} MB`);
  });

  await check('menus and themes can be clicked', async () => {
    await say('home');
    await stateWhere('the home sky', s => !s.page);
    await sleep(1500);
    await ui.getByRole('button', { name: 'Menu' }).click({ force: true });
    await ui.locator('#panel [data-do="settings"]').click({ force: true });
    await ui.locator('#settings [data-do="set:theme:aurora"]').click({ force: true });
    await stateWhere('the theme', s => s.settings.theme === 'aurora');
    await sleep(1000);
    screen('theme');
    await say('close');
  });

  await check('the settings have a tab of their own, and "back" gives a page back', async () => {
    await oneTab();
    await say('set:blocker', 'true');
    await open(`${base}/plain?kept`, '?kept');
    await say('settings', 'privacy');
    await stateWhere('the settings', s => s.settingsPage && s.section === 'privacy' && s.tabs.length === 2 && !s.page);
    await sleep(1500);
    screen('settings');
    await say('settings', 'look');
    await stateWhere('the same tab', s => s.section === 'look' && s.tabs.length === 2);
    await say('close');
    await stateWhere('the page', s => !s.settingsPage && s.page && s.url.includes('?kept'));
  });

  await check('the back arrow is offered only with a page to go back to', async () => {
    await oneTab();
    await say('new');
    await stateWhere('a new tab, with nothing behind it', s => s.tabs.length === 2 && !s.back);
    await open(`${base}/plain?first`, '?first');
    await stateWhere('the first page', s => s.page && s.back === false);
    await open(`${base}/plain?second`, '?second');
    await stateWhere('the second page', s => s.back === true);
    await say('back');
    await stateWhere('the first page again', s => s.url.includes('?first') && s.back === false);
    await say('close');
  });

  // With the real mouse: clicks made over the debugging port never meet the parts of the
  // window that Windows itself handles.
  await check('a tab opens its menu on a real right click', async () => {
    await oneTab();
    await say('new');
    await open(`${base}/plain?rc`, '?rc');
    for (const [layout, vertical] of [['featherfall', false], ['chrome', false], ['featherfall', true]]) {
      await say('set:layout', layout);
      await say('set:vertical_tabs', String(vertical));
      await sleep(2500);
      const at = await ui.evaluate(() => { const r = document.querySelector('#tabs .tab').getBoundingClientRect();
        return [screenX, screenY, r.x + r.width / 2, r.y + r.height / 2, devicePixelRatio, getComputedStyle(document.querySelector('#tabs .tab')).appRegion]; });
      const [sx, sy, x, y, ratio] = at;
      note(`  ${layout}${vertical ? ' down the side' : ''}: window ${sx},${sy}, tab ${x},${y}, ratio ${ratio}, region ${at[5]}`);
      powershell(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -Namespace ff -Name mouse -MemberDefinition '[DllImport("user32.dll")] public static extern void mouse_event(int f,int x,int y,int d,int e);'
[System.Windows.Forms.Cursor]::Position=New-Object System.Drawing.Point (${Math.round((sx + x) * ratio)}),(${Math.round((sy + y) * ratio)})
Start-Sleep -Milliseconds 300
[ff.mouse]::mouse_event(8,0,0,0,0); [ff.mouse]::mouse_event(16,0,0,0,0)`);
      await sleep(1500);
      screen(`rightclick-${layout}${vertical ? '-side' : ''}`);
      assert(await ui.locator('#tabmenu').isVisible(), `no menu in ${layout}${vertical ? ' down the side' : ''}`);
      await ui.keyboard.press('Escape');
      await sleep(500);
    }
    await say('set:layout', 'featherfall');
    await say('set:vertical_tabs', 'false');
  });

  await check('the window is dragged by the row of tabs with the real mouse', async () => {
    await oneTab();
    if ((await state()).maximized) await say('window', 'max');
    await sleep(1500);
    const [sx, sy, ratio] = await ui.evaluate(() => [screenX, screenY, devicePixelRatio]);
    // Where Windows has the window, which the page hears of only when it is told.
    const at = () => powershell(`Add-Type -Namespace ff -Name win -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; } [DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out R r);'
$r=New-Object ff.win+R
[void][ff.win]::GetWindowRect((Get-Process -Id ${app.pid}).MainWindowHandle, [ref]$r)
"$($r.L),$($r.T)"`).split(',').map(Number);
    const [wx, wy] = at();
    // A bare piece of the row, left of the window's buttons.
    const x = Math.round((sx + 500) * ratio), y = Math.round((sy + 30) * ratio);
    powershell(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type -Namespace ff -Name mouse -MemberDefinition '[DllImport("user32.dll")] public static extern void mouse_event(int f,int x,int y,int d,int e);'
$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function go($x,$y){[ff.mouse]::mouse_event(32769,[int](($x*65535)/($b.Width-1)),[int](($y*65535)/($b.Height-1)),0,0); Start-Sleep -Milliseconds 100}
go ${x} ${y}; [ff.mouse]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 400
1..10 | ForEach-Object { go (${x}+8*$_) (${y}+6*$_) }
[ff.mouse]::mouse_event(4,0,0,0,0)`);
    await sleep(1500);
    screen('dragged');
    const [nx, ny] = at();
    note(`  window from ${wx},${wy} to ${nx},${ny}`);
    assert(nx - wx > 30 && ny - wy > 20, `moved ${nx - wx},${ny - wy}`);
    await until('the page to know', async () => (await ui.evaluate(() => screenX)) - sx > 30, 5000);
  });

  await check('tabs are grouped from their menu', async () => {
    await oneTab();
    const first = (await state()).tabs[0].id;
    await open(`${base}/plain?one`, '?one');
    await say('new');
    await open(`${base}/plain?two`, '?two');
    const second = current(await state()).id;
    const group = (s, id) => s.tabs.find(t => t.id === id).group;
    await say('groupadd', `${first} ${second}`);
    await stateWhere('one group', s => group(s, first) && group(s, first) === group(s, second));
    await say('namegroup', `${first} Trip plans`);
    await stateWhere('its name', s => s.groups[group(s, first)] === 'Trip plans');
    await say('groupadd', `${first} ${second}`);
    await stateWhere('one left', s => group(s, first) && !group(s, second));
    await say('groupnew', first);
    await stateWhere('a new tab in the group', s => s.tabs.length === 3 && current(s).group === group(s, first));
  });

  await check('a popup is cut out of the page below it', async () => {
    await oneTab();
    await open(`${base}/article`, '/article');
    await ui.locator('.tab').first().click({ button: 'right', force: true });
    await sleep(1000);
    screen('tab-menu');
    await ui.keyboard.press('Escape');
    await ui.locator('#addr').click({ force: true });
    await ui.locator('#addr').fill('art');
    await sleep(1500);
    screen('suggestions');
    await ui.keyboard.press('Escape');
    await say('hole', '');
  });

  await check('passwords are kept sealed on this computer', async () => {
    const vault = path.join(data, 'Featherfall', 'passwords.ffpw');
    await say('pwcreate', 'correct horse battery');
    await stateWhere('an open vault', s => s.vault === 'open', 30000);
    await say('pwadd', JSON.stringify({ site: 'example.com', user: 'me@example.com', password: 'hunter2-hunter2' }));
    await say('panel', 'passwords');
    await stateWhere('one login', s => s.logins && s.logins.length === 1 && s.logins[0].site === 'example.com');
    assert(!JSON.stringify(await state()).includes('hunter2'), 'a password is in what the page is told');
    for (const word of ['hunter2', 'me@example.com', 'example.com', 'correct horse']) {
      assert(!fs.readFileSync(vault).includes(word), `${word} can be read in the file`);
    }
    await say('pwlock');
    await stateWhere('locked', s => s.vault === 'locked' && !(s.logins || []).length);
    await say('pwunlock', 'wrong password!');
    await sleep(3000);
    assert.strictEqual((await state()).vault, 'locked');
    await say('pwunlock', 'correct horse battery');
    await stateWhere('open again', s => s.vault === 'open' && s.logins.length === 1, 30000);
    await say('pwimport', 'url,username,password\nhttps://shop.test/a,me,p4ss-word-123\n');
    await stateWhere('an imported one', s => s.logins.length === 2);
    screen('passwords');
    await say('pwwipe', 'yes');
    await stateWhere('nothing saved', s => s.vault === 'none');
    assert(!fs.existsSync(vault));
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

  await check('the proxy setting sends pages, icons and list downloads through the proxy', async () => {
    const through = [];
    const proxy = http.createServer((req, res) => {
      through.push(req.url);
      res.writeHead(200, { 'content-type': 'text/html' }).end('<title>through the proxy</title>ok');
    });
    proxy.on('connect', (req, socket) => {
      through.push(req.url);
      socket.on('error', () => {});
      socket.end('HTTP/1.1 502 Bad Gateway\r\n\r\n');
    });
    await new Promise(r => proxy.listen(0, '127.0.0.1', r));
    await say('set:proxy_on', 'true');
    await sleep(500);
    assert.strictEqual((await state()).settings.proxy_on, false, 'on with no address');
    await say('set:proxy', `127.0.0.1:${proxy.address().port}`);
    await say('set:proxy_on', 'true');
    await stateWhere('the setting', s => s.settings.proxy_on);
    assert.strictEqual(await stop(), 0);
    fs.rmSync(path.join(data, 'Featherfall', 'lists', 'easyprivacy.txt'), { force: true });
    await start();
    await until('the list download at the proxy', () => through.some(u => u.startsWith('easylist.to:443')));
    await say('new');
    await open('http://ff-proxy.invalid/page', 'ff-proxy.invalid');
    await stateWhere('the page from the proxy', s => current(s).title === 'through the proxy');
    await say('add', 'ff-icon.invalid');
    await until('the icon request at the proxy', () => through.some(u => u.startsWith('ff-icon.invalid:443')));
    await say('set:proxy_on', 'false');
    await stateWhere('off again', s => !s.settings.proxy_on);
    proxy.close();
  });

  await check('import from Chrome and Firefox: history, bookmarks, and cookies that the site is sent', async () => {
    fakeFirefox();
    const sent = {};
    const proxy = http.createServer((req, res) => {
      sent[req.url] = req.headers.cookie || '';
      res.writeHead(200, { 'content-type': 'text/html' }).end('<title>fox</title>ok');
    });
    proxy.on('connect', (req, socket) => { socket.on('error', () => {}); socket.end('HTTP/1.1 502 Bad Gateway\r\n\r\n'); });
    await new Promise(r => proxy.listen(0, '127.0.0.1', r));
    await oneTab();
    await ui.evaluate(() => {
      const told = window.ff.note;
      window.ff.note = text => { window.__note = text; told(text); };
    });
    // The settings offer what was found.
    await say('settings', 'about');
    await ui.locator('button[data-do="importbrowser:firefox"]').waitFor();
    await ui.locator('button[data-do="importbrowser:chrome"]').click();
    await until('what came from Chrome', () => ui.evaluate(() => window.__note));
    assert.strictEqual(await ui.evaluate(() => window.__note), 'From Chrome: 1 cookies, 1 history pages, 1 bookmarks.');
    await ui.evaluate(() => { window.__note = ''; });
    await ui.locator('button[data-do="importbrowser:firefox"]').click();
    await until('what came from Firefox', () => ui.evaluate(() => window.__note));
    assert.strictEqual(await ui.evaluate(() => window.__note), 'From Firefox: 2 cookies, 1 history pages, 1 bookmarks.');
    await oneTab();
    await say('set:proxy', `127.0.0.1:${proxy.address().port}`);
    await say('set:proxy_on', 'true');
    await stateWhere('the setting', s => s.settings.proxy_on);
    assert.strictEqual(await stop(), 0);
    await start();
    await say('new');
    await open('http://www.ff-fox.invalid/under', 'www.ff-fox.invalid');
    await until('the page under the site', () => 'http://www.ff-fox.invalid/under' in sent);
    await open('http://ff-fox.invalid/itself', '/itself');
    await until('the site itself', () => 'http://ff-fox.invalid/itself' in sent);
    // A cookie for a site and all under it reaches both; one for the site alone does not.
    assert.match(sent['http://www.ff-fox.invalid/under'], /under=domain/);
    assert.doesNotMatch(sent['http://www.ff-fox.invalid/under'], /only=host/);
    assert.match(sent['http://ff-fox.invalid/itself'], /only=host/);
    // The Chrome cookie, unsealed with its own DPAPI-protected key, reaches its site too.
    await open('http://ff-chrome.invalid/page', '/page');
    await until('the Chrome cookie sent', () => 'http://ff-chrome.invalid/page' in sent);
    assert.match(sent['http://ff-chrome.invalid/page'], /csid=chromecookie/);
    await say('set:proxy_on', 'false');
    await stateWhere('off again', s => !s.settings.proxy_on);
    assert.strictEqual(await stop(), 0);
    await start();
    proxy.close();
  });

  await check('split screen, reader view, video speed, QR code and tabs down the side', async () => {
    await oneTab();
    await say('set:blocker', 'true');
    const article = await open(`${base}/article`, '/article');
    await say('reader');
    await until('the reader', () => article.evaluate(() => !!document.getElementById('ff-reader')));
    await say('reader');
    await until('the page again', () => article.evaluate(() => !document.getElementById('ff-reader')));
    await say('faster');
    await until('a faster video', () => article.evaluate(() => document.querySelector('video').playbackRate === 1.25));
    await say('normalspeed');
    await until('normal speed', () => article.evaluate(() => document.querySelector('video').playbackRate === 1));
    await say('panel', 'qr');
    await stateWhere('a code', s => s.qr && s.qr.size > 20);
    await say('panel', '');
    const first = (await state()).tabs[0].id;
    await say('group', 'green');
    await say('groupname', 'School');
    await stateWhere('the group', s => s.groups.green === 'School' && s.tabs[0].group === 'green');
    const whole = await article.evaluate(() => innerWidth);
    await say('new');
    const second = await open(`${base}/plain`, '/plain');
    await say('split', String(first));
    await until('two pages side by side', async () =>
      await second.evaluate(() => innerWidth) < whole * 0.6 && await article.evaluate(() => document.visibilityState === 'visible'));
    screen('split');
    await say('split', '');
    await until('one page again', () => second.evaluate(() => innerWidth).then(w => w > whole * 0.9));
    await say('set:vertical_tabs', 'true');
    await until('room for the tabs on the left', () => second.evaluate(() => innerWidth).then(w => w < whole - 150));
    await say('set:language', 'hu');
    await say('panel', 'menu');
    await sleep(1500);
    screen('vertical-hungarian');
    await say('panel', '');
    await say('set:language', 'en');
    await say('set:vertical_tabs', 'false');
  });

  await check('a tab left alone is closed to free memory, one with typed text is not', async () => {
    await oneTab();
    await say('set:sleep_after', '2');
    await say('set:close_after', '4');
    const form = await open(`${base}/form`, '/form');
    await form.locator('#note').pressSequentially('half a message');
    await say('new');
    const left = await open(`${base}/plain`, '/plain');
    await say('new');
    await until('the untouched page to be closed', () => left.isClosed(), 30000);
    await sleep(3000);
    assert(!form.isClosed(), 'the tab with typed text was closed');
    assert.strictEqual(await form.evaluate(() => document.querySelector('#note').value), 'half a message');
    // The closed one loads again when picked.
    await say('pick', (await state()).tabs.find(t => t.title === 'plain').id);
    await view('/plain');
    await say('set:sleep_after', '30');
    await say('set:close_after', '300');
  });

  await check('closing the last tab with "forget on close" ends cleanly', async () => {
    await oneTab();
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

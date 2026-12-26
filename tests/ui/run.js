// Drives ui/index.html in Chromium with a stand-in for src/app.rs.
//   node tests/ui/run.js [folder-for-pictures]
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const assert = require('assert');

// The page as src/look.rs hands it over: with its letters put in.
const font = (name) => fs.readFileSync(path.join(__dirname, '../../ui/fonts', name)).toString('base64');
const HTML = fs.readFileSync(path.join(__dirname, '../../ui/index.html'), 'utf8')
  .replace('__OUTFIT__', font('outfit-latin.woff2')).replace('__OUTFIT_EXT__', font('outfit-latin-ext.woff2'));
const shots = process.argv[2];
// Each language by its own name, as the page offers them.
const NAMED = Object.fromEntries([...HTML.match(/const LANGUAGES=\{(.*?)\};/)[1].matchAll(/(?:'([^']+)'|(\w+)):'([^']+)'/g)]
  .map((m) => [m[1] || m[2], m[3]]));
// The words of every language, as src/lang.rs has them.
const lang = path.join(__dirname, '../../ui/lang');
const WORDS = Object.fromEntries(fs.readdirSync(lang).map((f) => [f.slice(0, -5), JSON.parse(fs.readFileSync(path.join(lang, f), 'utf8'))]));

// What src/app.rs does with the page's messages, as far as the page can tell.
function fakeApp(WORDS) {
  const S = {
    settings: { theme: 'night', search: 'google', blocker: true, cookie_popups: true, block_permissions: true, strict_tracking: true,
      do_not_track: true, clean_links: true, sleep_after: 30, close_after: 300, round: true, motion: true, share_processes: false,
      restore_tabs: false, clear_on_close: false, dark_sites: true, extensions: false, proxy_on: false, proxy: '', corners: 32, planet_size: 100,
      vertical_tabs: false, dark_pages: false, update_check: true, bar_size: 100, tab_size: 100, custom: {}, language: 'en',
      accent: '', own_sky: '#0d1130', own_bar: '#20265a', colorblind: false, stars: true, shooting_star: true, clock: false,
      trackers: true, suggestions: true, translate_to: '', og_themes: false, og_planets: false, layout: 'featherfall', app_icon: 'now' },
    names: {}, planets: {},
    shortcuts: ['youtube.com', 'tiktok.com', 'instagram.com', 'roblox.com', 'wikipedia.org'],
    tabs: [], marks: [], seen: [], query: '', current: 0, next: 1, panel: '', icons: {}, memory: 212, sent: [], extensions: ['A <b>bad</b> name'],
  };
  // The app sends the defaults along; the page has none of its own.
  S.defaults = { ...S.settings, custom: {} };
  const tab = () => S.tabs.find((t) => t.id === S.current);
  const newTab = (priv) => {
    if (S.tabs.length >= 100) return;
    S.tabs.push({ id: S.next, url: '', last: '', title: '', private: priv, asleep: false, reveal: 0 });
    S.current = S.next++;
  };
  const byId = (id) => S.tabs.find((x) => x.id === +id);
  // Like the app: a tab that joins a group goes to stand after the others of its colour.
  const gather = (x) => {
    const i = S.tabs.indexOf(x), last = S.tabs.reduce((l, y, at) => (at !== i && !y.pinned && y.group === x.group ? at : l), -1);
    if (!x.group || x.pinned || last < 0) return;
    S.tabs.splice(i, 1); S.tabs.splice(last > i ? last : last + 1, 0, x);
  };
  const show = () => {
    const t = tab();
    if (!t) return;
    // Icons are no longer part of the state: they come before it, when the set changes.
    if (JSON.stringify(S.icons) !== S.sentIcons) { S.sentIcons = JSON.stringify(S.icons); window.ff.icons(JSON.parse(S.sentIcons)); }
    // As the app does: the words of the chosen language only, and only when it changes.
    if (S.worded !== S.settings.language) { S.worded = S.settings.language; window.ff.words(S.worded, WORDS[S.worded]); }
    window.ff.apply(JSON.parse(JSON.stringify({
      page: !!t.url && !t.reveal, settingsPage: !!t.settings, translated: !!t.translated,
      tabs: S.tabs.map((x) => ({ id: x.id, title: x.title, host: x.url.replace(/^.*?:\/\//, '').split(/[/?#]/)[0],
        page: !!x.url, settings: !!x.settings, translated: !!x.translated,
        asleep: x.asleep, muted: x.muted, sound: x.sound, private: x.private, pinned: !!x.pinned, group: x.group || '', split: S.split === x.id, current: x.id === S.current })),
      groups: S.groups || {}, update: S.update || null, updateState: S.updateState || null, qr: S.panel === 'qr' && t.url ? { size: 3, path: 'M0 0h1v1h-1z' } : null,
      bookmarked: S.marks.some((m) => m.url === t.url),
      names: S.names, planets: S.planets, back: !!t.url && !t.reveal && t.visits > 1, forward: !t.url && !!t.last, downloading: S.downloading || { busy: 0, part: null, done: false }, siteOff: !!S.siteOff, url: t.url, blocked: t.url ? 7 : 0, memory: S.memory, shortcuts: S.shortcuts, settings: S.settings, defaults: S.defaults,
      panel: S.panel || null, downloads: S.panel === 'downloads' ? S.downloads || [] : [],
      ...contract(t),
    })));
  };

  // ---- The settings tab and the password vault, as the contract has them ----
  Object.assign(S, { section: 'look', vault: 'none', master: '', logins: [], login: 1 });
  const siteOf = (url) => url.replace(/^https?:\/\//, '').split(/[/?#]/)[0].replace(/^www\./, '');
  const contract = (t) => {
    const open = S.vault === 'open', asked = open && (S.panel === 'passwords' || !!t.settings);
    return { settingsPage: !!t.settings, section: S.section, vault: S.vault, recovery: !!S.recovery,
      languages: t.settings ? [['en', 'English'], ['hu', 'Magyar'], ['de', 'Deutsch']] : [],
      logins: asked ? S.logins.map(({ id, site, user }) => ({ id, site, user })) : [],
      matches: open && t.url.startsWith('https://') ? S.logins.filter((l) => l.site === siteOf(t.url)).map((l) => l.id) : [],
      extensions: S.panel === 'extensions' || (t.settings && S.section === 'extensions') ? S.extensions : [] };
  };
  const add = (site, user, password) => S.logins.push({ id: S.login++, site: siteOf(site), user, password });
  // True when the command is one of the new ones, dealt with here.
  const ours = (cmd, arg) => {
    const t = tab();
    let note = '', secret = null;
    if (cmd === 'settings') {
      let s = S.tabs.find((x) => x.settings);
      if (!s) { newTab(false); s = tab(); s.settings = true; }
      S.current = s.id; S.panel = ''; if (arg) S.section = arg;
    } else if (cmd === 'section') S.section = arg;
    else if (cmd === 'pwcreate') { if (arg.length >= 8) { S.master = arg; S.vault = 'open'; } else note = 'Use at least 8 characters.'; }
    else if (cmd === 'pwunlock') { if (arg === S.master) S.vault = 'open'; else note = 'Wrong password.'; }
    else if (cmd === 'pwlock') S.vault = 'locked';
    else if (cmd === 'pwreckey') { S.recovery = 'ABCD-EFGH-JKMN-PQRS-TVWX-YZ01'; setTimeout(() => window.ff.recoveryKey(S.recovery), 0); }
    else if (cmd === 'pwrecover') { const typed = JSON.parse(arg); if (typed.code === S.recovery) { S.master = typed.master; S.vault = 'open'; } else note = 'That is not the recovery key.'; }
    else if (cmd === 'pwadd') { const l = JSON.parse(arg); add(l.site, l.user, l.password); }
    else if (cmd === 'pwdel') S.logins = S.logins.filter((l) => l.id !== +arg);
    else if (cmd === 'pwwipe') { if (arg === 'yes') { S.vault = 'none'; S.logins = []; S.master = ''; } }
    else if (cmd === 'pwshow') secret = S.logins.find((l) => l.id === +arg);
    else if (cmd === 'pwimport') { add('imported.example', 'from-a-file', 'x'); note = 'Added 1 passwords.'; }
    else if (cmd === 'pwsave') add(t.url, 'typed-here', 'y');
    else if (cmd === 'pwfill' || cmd === 'pwcopy' || cmd === 'pwuser') {}
    else if (cmd === 'pwkey') S.panel = 'passwords';
    else { if (cmd === 'go' && t.settings) t.settings = false; return false; }
    show();
    if (note) window.ff.note(note);
    if (secret) window.ff.secret(secret.id, secret.password);
    return true;
  };
  const has = (e, q) => (e.url + ' ' + e.title).toLowerCase().includes(q.toLowerCase());
  const found = () => { if (S.panel === 'history' || S.panel === 'bookmarks')
    window.ff.found(S.panel, (S.panel === 'history' ? S.seen : S.marks).filter((e) => has(e, S.query)), {}); };
  const command = (cmd, arg) => {
    S.sent.push([cmd, arg]);
    if (ours(cmd, arg)) return;
    let t = tab();
    // A search is a visit to the engine's page.
    if (cmd === 'search') { cmd = 'go'; arg = 'https://www.google.com/search?q=' + encodeURIComponent(arg); }
    if (cmd === 'go' && arg.trim()) {
      t.visits = (t.visits || 0) + 1;
      const star = !t.url && S.settings.motion && S.settings.shooting_star;
      t.url = t.last = /^https?:/.test(arg) ? arg : arg.includes('.') ? 'https://' + arg : 'https://www.google.com/search?q=' + encodeURIComponent(arg);
      if (star) { t.reveal = 1; setTimeout(() => { t.reveal = 0; show(); }, 1500); }
      if (!t.private) S.seen = [{ url: t.url, title: '' }, ...S.seen.filter((e) => e.url !== t.url)];
    } else if (cmd === 'bookmark') { if (t.url) S.marks = S.marks.some((m) => m.url === t.url) ? S.marks.filter((m) => m.url !== t.url) : [{ url: t.url, title: '<b>marked</b>' }, ...S.marks]; }
    else if (cmd === 'history') { S.panel = S.panel === 'history' ? '' : 'history'; }
    else if (cmd === 'lookup') { S.query = arg; found(); }
    else if (cmd === 'forget') { if (S.panel === 'history') S.seen = S.seen.filter((e) => e.url !== arg); else S.marks = S.marks.filter((e) => e.url !== arg); found(); }
    else if (cmd === 'clearhistory') { S.seen = []; found(); }
    else if (cmd === 'suggest') {
      window.ff.suggest(arg, arg ? [...S.marks, ...S.seen.filter((e) => !S.marks.some((m) => m.url === e.url))].filter((e) => has(e, arg)).slice(0, 6) : [], {});
      // The search engine answers a little later.
      if (arg && S.settings.suggestions) setTimeout(() => window.ff.searches(arg, [arg + ' weather', arg + ' news']), S.lag || 30);
      return;
    } else if (cmd === 'hole') { S.hole = arg; return; }
    else if (cmd === 'translate') { const x = byId(arg) || t; x.translated = !x.translated; }
    else if (cmd === 'qrfor') { window.ff.qr({ size: 3, path: 'M0 0h1v1h-1z', url: byId(arg).url }); return; }
    else if (['reader', 'faster', 'slower', 'normalspeed'].includes(cmd)) return;
    else if (cmd === 'new') newTab(t.private);
    else if (cmd === 'private') { S.panel = ''; newTab(true); }
    else if (cmd === 'pick') { S.current = +arg; tab().asleep = false; }
    else if (cmd === 'close') {
      const id = +arg || S.current, i = S.tabs.findIndex((x) => x.id === id);
      S.tabs.splice(i, 1);
      if (!S.tabs.length) newTab(false);
      else if (id === S.current) S.current = S.tabs[Math.min(i, S.tabs.length - 1)].id;
    } else if (cmd === 'back' || cmd === 'home') { t.url = ''; t.reveal = 0; }
    else if (cmd === 'forward') { if (!t.url) t.url = t.last; }
    else if (cmd === 'add') {
      let s = arg.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/^www\./, '').replace(/\/+$/, '');
      if (s && !/\s/.test(s)) { if (!s.includes('.')) s += '.com'; if (S.shortcuts.length < 9 && !S.shortcuts.includes(s)) S.shortcuts.push(s); }
    } else if (cmd === 'pin') {
      const i = S.tabs.findIndex((y) => y.id === (+arg || S.current)), [x] = S.tabs.splice(i, 1);
      x.pinned = !x.pinned; S.tabs.splice(S.tabs.filter((y) => y.pinned).length, 0, x); S.panel = '';
    } else if (cmd === 'tabmove') {
      const [id, to] = arg.split(' ').map(Number), [x] = S.tabs.splice(S.tabs.findIndex((y) => y.id === id), 1);
      const pins = S.tabs.filter((y) => y.pinned).length;
      S.tabs.splice(x.pinned ? Math.min(to, pins) : Math.max(to, pins), 0, x);
    } else if (cmd === 'pip' || cmd === 'screenshot') { S.panel = '';
    } else if (cmd === 'mute') { const x = S.tabs.find((y) => y.id === +arg); x.muted = !x.muted; }
    else if (cmd === 'site') S.siteOff = !S.siteOff;
    else if (cmd === 'split') { S.split = arg ? +arg : 0; S.panel = ''; }
    else if (cmd === 'group') { const [a, b] = arg.includes(' ') ? arg.split(' ') : [S.current, arg]; byId(a).group = b; gather(byId(a)); }
    else if (cmd === 'groupadd') {
      const [a, b] = arg.split(' ').map(byId);
      if (a.group && b.group === a.group) b.group = '';
      else { a.group ||= ['blue', 'green', 'yellow', 'red', 'pink', 'purple'].find((c) => !S.tabs.some((x) => x.group === c)) || 'blue'; b.group = a.group; gather(b); }
    } else if (cmd === 'groupnew') { const g = byId(arg); newTab(g.private); const made = tab(); made.group = g.group || ''; gather(made); }
    else if (cmd === 'namegroup') { const i = arg.indexOf(' '); (S.groups ||= {})[byId(arg.slice(0, i)).group] = arg.slice(i + 1); }
    else if (cmd === 'planet') { const [site, look] = arg.split(' '); if (look === 'auto') delete S.planets[site]; else S.planets[site] = look; }
    else if (cmd === 'move' || cmd === 'rename') {
      const i = arg.indexOf(' '), site = arg.slice(0, i), rest = arg.slice(i + 1), from = S.shortcuts.indexOf(site);
      if (from < 0) return show();
      if (cmd === 'move') { S.shortcuts.splice(from, 1); S.shortcuts.splice(+rest, 0, site); }
      else if (rest.trim()) S.names[site] = rest.trim(); else delete S.names[site];
    } else if (cmd === 'remove') S.shortcuts = S.shortcuts.filter((s) => s !== arg);
    else if (cmd === 'panel') S.panel = arg;
    else if (cmd === 'background') { S.picture = arg; window.ff.background(arg); }
    else if (cmd === 'nopicture') window.ff.background(null);
    else if (cmd === 'ready') window.ff.background(null);
    else if (cmd === 'default' && arg.startsWith('custom.')) delete S.settings.custom[arg.slice(7)];
    else if (cmd === 'default') S.settings[arg] = JSON.parse(JSON.stringify(S.defaults[arg]));
    else if (cmd === 'set:custom') S.settings.custom = JSON.parse(arg);
    else if (cmd.startsWith('set:custom.')) { if (arg) S.settings.custom[cmd.slice(11)] = arg; }
    else if (cmd.startsWith('set:')) {
      const k = cmd.slice(4);
      S.settings[k] = typeof S.settings[k] === 'boolean' ? arg === 'true' : typeof S.settings[k] === 'number' ? +arg : arg;
    }
    show();
  };
  newTab(false);
  window.app = { S, show, command };
  window.ipc = { postMessage: (m) => setTimeout(() => command(...JSON.parse(m)), 0) };
}

// ---- A Default button for every option, plain icons and the colourblind mode. ----
async function defaultsAndColours(page, { press, wait, settingsPage, shot, last }) {
  const dim = (key) => page.getAttribute(`#settings [data-def="${key}"]`, 'aria-disabled');
  const value = (key) => page.evaluate((k) => window.app.S.settings[k], key);
  const set = async (key, v) => { await page.evaluate(([k, x]) => window.app.command('set:' + k, x), [key, String(v)]); await wait(100); };
  // Every option of every section has one, named after it, and it puts back what the app says.
  for (const section of ['look', 'search', 'privacy', 'tabs', 'extensions', 'about']) {
    await settingsPage(section);
    const bare = await page.evaluate(() => [...document.querySelectorAll('#settings .spage :is([data-sw], [data-set], .seg, #proxy, .skies, #pick)')]
      .filter((e) => !e.closest('.opt')?.querySelector('[data-def]')).map((e) => e.outerHTML.slice(0, 80)));
    assert.deepStrictEqual(bare, [], 'no option without a Default button in ' + section);
    const keys = await page.evaluate(() => [...document.querySelectorAll('#settings [data-def]')].map((b) => b.dataset.def));
    for (const key of keys.filter((k) => k !== 'picture' && k !== 'language')) {
      const was = await page.evaluate((k) => window.app.S.defaults[k], key);
      const other = typeof was === 'boolean' ? !was : typeof was === 'number' ? (key.startsWith('c') && key !== 'close_after' ? 4 : 0)
        : { theme: 'sea', search: 'brave', translate_to: 'de', proxy: 'a:1' }[key] || '#123456';
      const now = await value(key);
      // Your own colours are only shown with that theme.
      if (key.startsWith('own_')) await set('theme', 'own');
      await set(key, was);
      assert.equal(await dim(key), 'true', key + ' is dimmed at its default');
      await set(key, other);
      assert.equal(await dim(key), 'false', key);
      await page.focus(`#settings [data-def="${key}"]`);
      await page.keyboard.press('Enter');
      await wait(100);
      assert.deepStrictEqual(await last(), ['default', key]);
      assert.deepStrictEqual([await value(key), await dim(key)], [was, 'true'], key);
      assert.equal(await page.evaluate(() => document.activeElement.dataset.def), key, 'focus stays');
      await page.keyboard.press('Enter');
      assert.deepStrictEqual(await last(), ['default', key]);
      await set(key, now);
      if (key.startsWith('own_')) await set('theme', was && 'night');
    }
  }
  await settingsPage('look');
  assert.equal(await page.getByRole('button', { name: 'Default Corners' }).count(), 1);
  // The default is the app's word, not the page's.
  await page.evaluate(() => { window.app.S.defaults.corners = 12; window.app.show(); });
  await wait(100);
  assert.equal(await dim('corners'), 'false');
  await press('#settings [data-def="corners"]');
  assert.equal(await value('corners'), 12);
  await page.evaluate(() => { window.app.S.defaults.corners = 32; window.app.command('set:corners', '32'); });
  // A shortcut's own name can be taken off again.
  await page.evaluate(() => { window.app.S.names = { 'youtube.com': 'Videos' }; window.app.show(); });
  await settingsPage('shortcuts');
  await press('#settings [data-do="unname:0"]');
  assert.deepStrictEqual(await last(), ['rename', 'youtube.com ']);
  assert.equal(await page.getAttribute('#settings [data-do="unname:0"]', 'aria-disabled'), 'true');
  // Icons are lines in the colour of the writing: no discs.
  const icons = await page.evaluate(() => [...document.querySelectorAll('#settings nav .orb')].map((o) => {
    const s = getComputedStyle(o), svg = getComputedStyle(o.querySelector('svg'));
    return [s.backgroundImage, s.backgroundColor, svg.stroke === getComputedStyle(o.closest('button')).color]; }));
  assert.equal(icons.length, 8);
  for (const i of icons) assert.deepStrictEqual(i, ['none', 'rgba(0, 0, 0, 0)', true]);
  // Colourblind: other colours, and something besides colour.
  await settingsPage('look');
  await shot('look');
  await page.evaluate(() => { const S = window.app.S; S.tabs[0].group = 'red'; S.groups = { red: 'School' }; window.app.show(); });
  const mark = () => page.evaluate(() => { const t = document.querySelector('#tabs .tab.grouped'), m = getComputedStyle(t, '::before');
    return [m.content, t.style.getPropertyValue('--group') !== getComputedStyle(t).getPropertyValue('--group').trim()]; });
  assert.deepStrictEqual(await mark(), ['none', false]);
  await press('#settings [data-sw="colorblind"]');
  assert.equal(await page.evaluate(() => document.body.classList.contains('cb')), true);
  assert.deepStrictEqual(await mark(), ['"\u25c6" / ""'.replace('\u25c6', '\u25c6'), true]);
  assert.match(await page.evaluate(() => getComputedStyle(document.querySelector('#settings [data-sw="colorblind"] .sw'), '::after').content), /\u2713/);
  await wait(400);
  await shot('look-colourblind');
  await set('dark_sites', false);
  await wait(400);
  await shot('look-colourblind-light');
  await page.click('#tabs .tab .t >> nth=0', { button: 'right' });
  await page.click('#tabmenu [data-m="group"]');
  await wait(300);
  await shot('colourblind-groups');
  await page.keyboard.press('Escape');
  await settingsPage('privacy');
  await wait(300);
  await shot('privacy-colourblind');
  await page.evaluate(() => { window.app.S.siteOff = true; window.app.command('new', ''); window.app.command('go', 'https://a.example/'); });
  await wait(1800);
  await shot('shield-off-colourblind');
  await page.evaluate(() => { window.app.S.siteOff = false; window.app.command('close', ''); });
  await settingsPage('look');
  await set('dark_sites', true);
  await set('language', 'hu');
  await wait(300);
  assert.match(await page.textContent('#settings'), /Színtévesztő mód/);
  await shot('look-hu');
  await set('language', 'en');
  await wait(300);
  await page.evaluate(() => { const S = window.app.S; delete S.tabs[0].group; S.groups = {}; S.names = {}; window.app.show(); });
  await press('#settings [data-def="colorblind"]');
  assert.equal(await page.evaluate(() => document.body.classList.contains('cb')), false);
}

// ---- Tabs and popups: square icons, the strip at the left, the tab menu, the black hole,
// suggestions and translation. Each part starts a browser page of its own. ----
async function tabsAndPopups(browser, errors) {
  let p;
  const open = async () => {
    if (p) await p.close();
    p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
    p.on('pageerror', (e) => errors.push(e.message));
    p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    await p.addInitScript(fakeApp, WORDS);
    await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
    await p.goto('http://ff.test/');
    await p.waitForTimeout(500);
  };
  const wait = (ms) => p.waitForTimeout(ms);
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  const click = async (sel) => { await p.click(sel, { timeout: 4000 }); await wait(80); };
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(80); };
  // Web pages, each in a tab of its own, without the shooting star.
  const visit = async (...urls) => { await p.evaluate((urls) => { window.app.S.settings.shooting_star = false;
    urls.forEach((u, i) => { if (i) window.app.command('new', ''); window.app.command('go', u); }); }, urls); await wait(80); };
  const ids = () => p.evaluate(() => window.app.S.tabs.map((t) => t.id));
  // The last thing asked of the app, leaving out what popups and typing ask on their own.
  const last = () => p.evaluate(() => window.app.S.sent.filter((m) => !['suggest', 'hole'].includes(m[0])).at(-1));
  const hole = () => p.evaluate(() => window.app.S.hole || '');
  // The hole the app is asked to cut is the popup, to the pixel, with its corners.
  const holed = async (sel) => {
    await wait(300);
    const box = await p.evaluate((sel) => { const e = document.querySelector(sel), r = e.getBoundingClientRect();
      return [r.left, r.top, r.width, r.height, parseFloat(getComputedStyle(e).borderTopLeftRadius)]; }, sel);
    const got = await hole();
    assert.equal(got.split(' ').length, 5, `${sel}: a hole, not "${got}"`);
    got.split(' ').forEach((v, i) => assert.ok(Math.abs(v - box[i]) <= 1, `${sel}: hole ${got}, popup ${box.map(Math.round)}`));
  };
  const inWindow = async (sel) => assert.equal(await p.evaluate((sel) => { const r = document.querySelector(sel).getBoundingClientRect();
    return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }, sel), true, sel + ' is inside the window');
  const rightClick = async (nth) => { await p.locator('#tabs .tab').nth(nth).click({ button: 'right', timeout: 4000 }); await wait(250); };
  const items = () => p.locator('#tabmenu .item .label').allTextContents();
  const gone = async (why) => { await wait(60); assert.equal(await p.isVisible('#tabmenu'), false, why); assert.equal(await hole(), '', why + ': the hole closes'); };
  const red = () => p.evaluate(() => { const c = document.createElement('canvas'); c.width = c.height = 32;
    const g = c.getContext('2d'); g.fillStyle = '#e33'; g.fillRect(0, 0, 32, 32); return c.toDataURL(); });

  // Site pictures are shown as they are: square, and with no coloured disc behind a tab's.
  await open();
  await visit('https://en.wikipedia.org/');
  await p.evaluate((u) => { window.app.S.icons = { 'en.wikipedia.org': u, 'youtube.com': u }; window.app.show(); }, await red());
  await wait(200);
  const chip = () => p.evaluate(() => { const m = document.querySelector('#tabs .tab.on .mini'), i = m.querySelector('img.favicon'), of = (e) => e && getComputedStyle(e);
    return { disc: of(m).backgroundColor, clip: of(i)?.clipPath, corners: of(i)?.borderRadius, letter: of(m.firstElementChild).display }; });
  assert.deepStrictEqual(await chip(), { disc: 'rgba(0, 0, 0, 0)', clip: 'none', corners: '0px', letter: 'none' });
  assert.equal(await p.evaluate(() => getComputedStyle(document.querySelector('[data-url="youtube.com"] image.favicon')).clipPath), 'none', 'on a planet too');
  await shot('tabs-icons');
  await p.evaluate(() => { window.app.S.icons = { 'en.wikipedia.org': 'data:image/png;base64,AAAA' }; window.app.show(); });
  await wait(300);
  assert.notEqual((await chip()).disc, 'rgba(0, 0, 0, 0)', 'a broken picture leaves the letter on its disc');
  assert.notEqual((await chip()).letter, 'none');

  // A new tab is ready to be typed into: the search field has the keyboard.
  await open();
  const typing = () => p.evaluate(() => document.activeElement?.id || '');
  await app('new');
  await wait(100);
  assert.equal(await typing(), 'where', 'a new tab: the search field');
  await p.keyboard.type('abc');
  assert.equal(await p.inputValue('#where'), 'abc');
  await app('go', 'example.org');
  await wait(1800);
  await app('private');
  await wait(100);
  assert.equal(await typing(), 'where', 'a new private tab, from a web page');

  // The bar at the bottom of the home page holds still; it still sinks with the shooting star.
  await open();
  assert.equal(await p.evaluate(() => document.querySelector('#bottom .bar').getAnimations().length), 0, 'the bar holds still');
  await p.fill('#where', 'example.org');
  await p.press('#where', 'Enter');
  await wait(150);
  assert.equal(await p.evaluate(() => document.getElementById('bottom').getAnimations().some((a) => a.animationName === 'sink')), true, 'it sinks with the star');

  // With more than one tab the strip stays at the left, also on a new tab and on a settings page.
  await open();
  const rail = () => p.evaluate(() => { const r = document.getElementById('tabs').getBoundingClientRect(); return [Math.round(r.left), Math.round((r.left + r.right) / 2)]; });
  assert.ok(Math.abs((await rail())[1] - 640) <= 2, 'one tab: in the middle');
  await app('new');
  await wait(1500);
  assert.equal((await rail())[0], 24, 'two tabs: at the left');
  await shot('tabs-home');
  await app('close');
  await wait(1500);
  assert.ok(Math.abs((await rail())[1] - 640) <= 2, 'one tab again: in the middle');
  await visit('https://a.example/');
  await wait(1500);
  await app('new');
  for (let i = 0; i < 6; i++) { assert.equal((await rail())[0], 24, 'New tab does not send the strip to the middle'); await wait(150); }
  await app('close');
  await p.evaluate(() => { window.app.S.tabs[0].settings = true; window.app.S.tabs[0].url = ''; window.app.show(); });
  await wait(1500);
  assert.equal((await rail())[0], 24, 'a settings page: at the left');
  assert.equal(await p.textContent('#tabs .tab .t'), 'Settings');
  assert.equal(await p.locator('#tabs .tab .mini svg path').count(), 1, 'with a gear');

  // The menu of a tab: what a right click on it offers.
  await open();
  await visit('https://a.example/', 'https://b.example/');
  await app('new');
  let [a, b, blank] = await ids();
  await rightClick(0);
  assert.equal(await p.isVisible('#tabmenu'), true);
  assert.deepStrictEqual(await items(), ['Pin this tab', 'Mute tab', 'Tab group', 'Split screen', 'Reader view', 'Translate', 'Video speed',
    'Picture in picture', 'QR code for this page', 'Save page screenshot', 'Close tab']);
  assert.equal(await p.locator('#tabs .tab.menued').count(), 1, 'the tab it belongs to is marked');
  await holed('#tabmenu');
  await inWindow('#tabmenu');
  await shot('tabs-menu');
  await rightClick(2);
  assert.deepStrictEqual(await items(), ['Pin this tab', 'Tab group', 'Close tab'], 'a tab with no page');
  await p.evaluate(() => { window.app.S.tabs[2].settings = true; window.app.show(); });
  await rightClick(2);
  assert.deepStrictEqual(await items(), ['Pin this tab', 'Close tab'], 'a settings tab');
  await p.evaluate(() => { window.app.S.tabs[2].settings = false; window.app.show(); });
  await p.keyboard.press('Escape');

  // It closes on Escape, a click elsewhere, a page taking the keyboard, and when the tabs change.
  await rightClick(0);
  await p.keyboard.press('Escape');
  await gone('Escape');
  assert.equal(await p.evaluate(() => document.activeElement.matches('#tabs .tab:first-child .t')), true, 'focus goes back to the tab');
  await rightClick(0);
  await p.mouse.click(640, 700);
  await gone('a click elsewhere');
  await rightClick(0);
  await p.evaluate(() => window.ff.away());
  await gone('the page took the keyboard');
  await rightClick(0);
  await p.evaluate(() => { window.app.S.memory = 999; window.app.S.tabs[0].title = 'A new title'; window.app.show(); });
  assert.equal(await p.isVisible('#tabmenu'), true, 'other news leaves it open');
  await app('new');
  await gone('the tabs changed');
  await app('close');

  // By keyboard.
  await p.locator('#tabs .tab .t').nth(1).focus();
  await p.keyboard.press('Shift+F10');
  await wait(100);
  const focused = () => p.evaluate(() => document.activeElement.dataset.m);
  assert.equal(await focused(), 'pin', 'opened by keyboard, the first choice has focus');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('ArrowDown');
  assert.equal(await focused(), 'group');
  await p.keyboard.press('ArrowUp');
  assert.equal(await focused(), 'mute');
  await p.keyboard.press('Enter');
  await wait(100);
  assert.deepStrictEqual(await last(), ['mute', String(b)]);
  await gone('a choice was made');
  assert.equal(await p.evaluate(() => document.activeElement.matches('#tabs .tab:nth-child(2) .t')), true);
  await p.keyboard.press('ContextMenu');
  await wait(100);
  assert.equal(await p.isVisible('#tabmenu'), true, 'the menu key opens it too');
  await p.keyboard.press('Escape');

  // Every choice asks for the tab it was opened on, after the hole has closed.
  for (const m of ['pin', 'mute', 'reader', 'translate', 'pip', 'screenshot']) {
    await rightClick(0);
    await click(`#tabmenu [data-m="${m}"]`);
    assert.deepStrictEqual(await last(), [m, String(a)]);
    await gone(m);
    assert.deepStrictEqual(await p.evaluate(() => window.app.S.sent.filter((s) => s[0] !== 'suggest').slice(-2).map((s) => s[0])), ['hole', m]);
  }
  await rightClick(0);
  assert.deepStrictEqual((await items()).slice(0, 2), ['Unpin this tab', 'Unmute tab']);
  assert.ok((await items()).includes('Show original'), 'a translated page goes back');
  await p.keyboard.press('Escape');
  await app('pick', a);
  await rightClick(0);
  for (const m of ['slower', 'normalspeed', 'faster']) {
    await click(`#tabmenu [data-m="${m}"]`);
    assert.deepStrictEqual(await last(), [m, String(a)]);
    assert.equal(await p.isVisible('#tabmenu'), true, 'the speed can be pressed again');
  }

  // The QR code comes into the menu.
  await click('#tabmenu [data-m="qr"]');
  assert.deepStrictEqual(await last(), ['qrfor', String(a)]);
  assert.equal(await p.locator('#tabmenu svg.qr path').count(), 1);
  await holed('#tabmenu');
  await shot('tabs-qr');
  await p.evaluate(() => window.ff.qr({ size: 0, path: '', url: '' }));
  assert.match(await p.textContent('#tabmenu'), /too long for a code/);
  await p.keyboard.press('Escape');

  // Close from the menu.
  await rightClick(2);
  await click('#tabmenu [data-m="close"]');
  assert.deepStrictEqual(await last(), ['close', String(blank)]);
  assert.equal(await p.locator('.blackhole').count(), 1);
  await gone('closed');

  // A tab group: colours, the other tabs, a name, a new tab in it, and out again.
  await open();
  await visit('https://a.example/', 'https://b.example/', 'https://c.example/');
  [a, b] = await ids();
  await rightClick(0);
  await click('#tabmenu [data-m="group"]');
  assert.equal(await p.locator('#tabmenu .swatches button').count(), 6);
  assert.deepStrictEqual(await p.locator('#tabmenu [data-m="add"] .label').allTextContents(), ['B', 'C']);
  assert.equal(await p.locator('#tabmenu input, #tabmenu [data-m="ungroup"]').count(), 0, 'no group yet: no name, nothing to leave');
  await click('#tabmenu [data-m="colour"][data-arg="green"]');
  assert.deepStrictEqual(await last(), ['group', `${a} green`]);
  assert.equal(await p.getAttribute('#tabmenu [data-arg="green"]', 'aria-checked'), 'true');
  await click(`#tabmenu [data-m="add"][data-arg="${b}"]`);
  assert.deepStrictEqual(await last(), ['groupadd', `${a} ${b}`]);
  assert.equal(await p.getAttribute(`#tabmenu [data-m="add"][data-arg="${b}"]`, 'aria-checked'), 'true');
  // The app stands a group together, which moves tabs about: the menu stays.
  const c = (await ids())[2], member = (id) => click(`#tabmenu [data-m="add"][data-arg="${id}"]`);
  await member(b);
  await member(c);
  assert.deepStrictEqual(await ids(), [a, c, b]);
  assert.equal(await p.isVisible('#tabmenu'), true, 'moved tabs are the same tabs');
  assert.deepStrictEqual(await p.locator('#tabmenu [data-m="add"] .label').allTextContents(), ['C', 'B'], 'listed as they stand now');
  await member(c);
  await member(b);
  assert.deepStrictEqual(await ids(), [a, b, c]);
  await p.fill('#tabmenu input', 'School');
  await p.press('#tabmenu input', 'Enter');
  await wait(100);
  assert.deepStrictEqual(await last(), ['namegroup', `${a} School`]);
  assert.equal(await p.textContent('#tabs .gname'), 'School');
  await holed('#tabmenu');
  await inWindow('#tabmenu');
  await shot('tabs-group');
  await p.fill('#tabmenu input', 'Schoo');
  await p.evaluate(() => { window.app.S.tabs[2].title = 'Later'; window.app.show(); });
  assert.equal(await p.inputValue('#tabmenu input'), 'Schoo', 'typing survives a new state');
  assert.deepStrictEqual(await last(), ['namegroup', `${a} School`], 'and nothing half typed is sent');
  await p.mouse.click(640, 700);
  await wait(100);
  assert.deepStrictEqual(await last(), ['namegroup', `${a} Schoo`], 'a name typed and left is kept');
  await rightClick(0);
  await click('#tabmenu [data-m="group"]');
  await p.fill('#tabmenu input', 'Nope');
  await p.keyboard.press('Escape');
  await wait(100);
  assert.deepStrictEqual(await last(), ['namegroup', `${a} Schoo`], 'Escape throws it away');
  await rightClick(0);
  await click('#tabmenu [data-m="group"]');
  await click('#tabmenu [data-m="newin"]');
  assert.deepStrictEqual(await last(), ['groupnew', String(a)]);
  await gone('a new tab');
  assert.equal(await p.evaluate(() => window.app.S.tabs.find((t) => t.id === window.app.S.current).group), 'green');
  await rightClick(0);
  await click('#tabmenu [data-m="group"]');
  await click('#tabmenu [data-m="ungroup"]');
  assert.deepStrictEqual(await last(), ['group', `${a} `]);
  assert.equal(await p.locator('#tabmenu input').count(), 0);
  await click('#tabmenu [data-m="back"]');
  assert.equal(await focused(), 'group', 'back to the choice it came from');

  // Split screen, for the tab shown and for one that is not.
  await open();
  await visit('https://a.example/', 'https://b.example/');
  await app('new');
  [a, b] = await ids();
  await app('pick', a);
  await rightClick(0);
  await click('#tabmenu [data-m="split"]');
  assert.deepStrictEqual(await p.locator('#tabmenu [data-m="beside"] .label').allTextContents(), ['B'], 'only the other pages');
  await click('#tabmenu [data-m="beside"]');
  assert.deepStrictEqual(await last(), ['split', String(b)]);
  await gone('split');
  assert.equal(await p.locator('#tabs .tab.split').count(), 1);
  await rightClick(0);
  await click('#tabmenu [data-m="split"]');
  await click('#tabmenu [data-m="unsplit"]');
  assert.deepStrictEqual(await last(), ['split', '']);
  await rightClick(1);
  await click('#tabmenu [data-m="split"]');
  assert.deepStrictEqual(await p.locator('#tabmenu [data-m="beside"] .label').allTextContents(), ['Show beside the current page']);
  await click('#tabmenu [data-m="beside"]');
  assert.deepStrictEqual(await last(), ['split', String(b)]);
  await rightClick(2);
  assert.ok((await items()).includes('Close split screen'), 'a split can be ended from a tab without a page');
  await click('#tabmenu [data-m="unsplit"]');
  assert.deepStrictEqual(await last(), ['split', '']);

  // In a small window the menu stays inside it.
  await p.setViewportSize({ width: 760, height: 520 });
  await rightClick(0);
  await inWindow('#tabmenu');
  await holed('#tabmenu');
  await shot('tabs-menu-small');
  await p.keyboard.press('Escape');

  // A closed tab is swallowed by a black hole, where it stood.
  await open();
  await visit('https://a.example/', 'https://b.example/', 'https://c.example/');
  await wait(1500);
  const stood = await p.locator('#tabs .tab').nth(1).boundingBox();
  const freeze = (t) => p.evaluate((t) => document.getAnimations().forEach((x) => { x.pause(); x.currentTime = t; }), t);
  const thaw = () => p.evaluate(() => document.getAnimations().forEach((x) => x.play()));
  // Left, right and bottom of all that is drawn.
  const reach = () => p.evaluate(() => { const r = [...document.querySelectorAll('.blackhole *')].map((e) => e.getBoundingClientRect()).filter((r) => r.width && r.height);
    return [Math.min(...r.map((x) => x.left)), Math.max(...r.map((x) => x.right)), Math.max(...r.map((x) => x.bottom))]; });
  await p.locator('#tabs .tab').nth(1).hover();
  await p.locator('#tabs .tab').nth(1).locator('.x').click();
  await p.waitForSelector('.blackhole', { state: 'attached' });
  assert.equal(await p.textContent('.blackhole .prey .t'), 'B', 'the closed tab goes in');
  const at = await p.evaluate(() => { const r = document.querySelector('.blackhole .core').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; });
  assert.ok(Math.abs(at[0] - stood.x - stood.width / 2) < 3 && Math.abs(at[1] - stood.y - stood.height / 2) < 3, `where it stood: ${at}`);
  for (let t = 0; t <= 700; t += 70) {
    await freeze(t);
    const [left, , bottom] = await reach();
    assert.ok(left >= -8 && bottom <= 138, `above the page at ${t} ms: ${left} ${bottom}`);
    if (t === 280 || t === 420) await shot('tabs-blackhole-' + t);
  }
  await thaw();
  await wait(900);
  assert.equal(await p.locator('.blackhole').count(), 0, 'then the hole goes');
  // Down the side, on a web page, all of it stays in the column.
  await app('set:vertical_tabs', 'true');
  await visit('https://a.example/');
  await app('new');
  await app('go', 'https://d.example/');
  await wait(1500);
  await app('close', (await ids())[1]);
  await p.waitForSelector('.blackhole', { state: 'attached' });
  for (let t = 0; t <= 700; t += 70) {
    await freeze(t);
    const [left, right] = await reach();
    assert.ok(left >= 0 && right <= 220, `in the column at ${t} ms: ${left} to ${right}`);
    if (t === 280) await shot('tabs-blackhole-side');
  }
  await thaw();
  await wait(900);
  // Not with animations off, or where less motion is asked for.
  await app('set:motion', 'false');
  await app('close', (await ids())[0]);
  assert.equal(await p.locator('.blackhole').count(), 0);
  await app('set:motion', 'true');
  await p.emulateMedia({ reducedMotion: 'reduce' });
  await app('new');
  await app('close');
  assert.equal(await p.locator('.blackhole').count(), 0);
  await p.emulateMedia({ reducedMotion: null });

  // Suggestions: history and bookmarks first, then what the search engine thinks.
  await open();
  await visit('https://en.wikipedia.org/');
  const rows = () => p.evaluate(() => [...document.querySelectorAll('#suggest button')].map((x) => [x.classList.contains('web') ? 'search' : 'page', x.querySelector('.t').textContent, x.getAttribute('aria-selected')]));
  const typed = async (text) => { await p.click('#addr'); await p.keyboard.type(text); await wait(200); };
  await typed('wik');
  assert.deepStrictEqual((await rows()).map((r) => r.slice(0, 2)), [['page', 'Wikipedia'], ['search', 'wik weather'], ['search', 'wik news']]);
  assert.equal(await p.locator('#suggest .web svg.lens').count(), 2, 'searches are marked with a magnifier');
  await holed('#suggest');
  await shot('tabs-suggest');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('ArrowDown');
  assert.equal((await rows())[1][2], 'true');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('Enter');
  await wait(100);
  assert.deepStrictEqual(await last(), ['search', 'wik news']);
  assert.equal(await p.isVisible('#suggest'), false);
  assert.equal(await hole(), '');
  await typed('wik');
  await p.keyboard.press('ArrowUp');
  await p.keyboard.press('Enter');
  await wait(100);
  assert.deepStrictEqual(await last(), ['search', 'wik news'], 'up from the field is the last one');
  await typed('wik');
  await click('#suggest button.web >> nth=0');
  assert.deepStrictEqual(await last(), ['search', 'wik weather']);
  await typed('wik');
  const rim = await p.locator('#suggest').boundingBox();
  await p.mouse.click(rim.x + 3, rim.y + 30);
  await wait(100);
  assert.equal(await p.isVisible('#suggest'), true, 'a click on the rim of the list leaves it open');
  await p.keyboard.press('Escape');
  await wait(100);
  assert.equal(await p.isVisible('#suggest'), false, 'Escape closes the list');
  assert.equal(await hole(), '');
  await typed('k');
  await p.evaluate(() => window.ff.away());
  assert.equal(await p.isVisible('#suggest'), false, 'so does a page taking the keyboard');
  assert.equal(await hole(), '');
  // The engine's late answer leaves the choice where it was; an answer for other words is dropped.
  await p.evaluate(() => { document.activeElement.blur(); window.app.S.lag = 500; });
  await typed('wik');
  await p.keyboard.press('ArrowDown');
  const searches = async () => (await rows()).filter((r) => r[0] === 'search').map((r) => r[1]);
  assert.deepStrictEqual(await searches(), [], 'the engine has not answered yet');
  await wait(700);
  assert.equal((await rows())[0][2], 'true');
  assert.deepStrictEqual(await searches(), ['wik weather', 'wik news']);
  await p.evaluate(() => window.ff.searches('zzz', ['for other words']));
  assert.deepStrictEqual(await searches(), ['wik weather', 'wik news']);
  // The home search field: the same list, and a search flies off with the shooting star.
  await p.evaluate(() => { document.activeElement.blur(); window.app.S.lag = 30; window.app.S.settings.shooting_star = true; window.app.command('home', ''); });
  await wait(600);
  await p.click('#where');
  await p.keyboard.type('moon');
  await wait(200);
  assert.deepStrictEqual((await rows()).map((r) => r.slice(0, 2)), [['search', 'moon weather'], ['search', 'moon news']]);
  await holed('#suggest');
  await inWindow('#suggest');
  await shot('tabs-suggest-home');
  assert.equal(await p.$eval('#cloud svg', (e) => getComputedStyle(e).overflow), 'visible', 'the glow round the cloud is not cut off in a box');
  await click('#suggest button.web >> nth=0');
  assert.deepStrictEqual(await last(), ['search', 'moon weather']);
  assert.equal(await p.locator('#comet').count(), 1, 'with the shooting star');
  assert.equal(await hole(), '');

  // Translate, in the address bar of a web page.
  await open();
  assert.equal(await p.isVisible('#translate'), false);
  await visit('https://a.example/');
  assert.equal(await p.isVisible('#translate'), true);
  assert.equal(await p.getAttribute('#translate', 'aria-pressed'), 'false');
  await click('#translate');
  assert.deepStrictEqual(await last(), ['translate', '']);
  assert.equal(await p.getAttribute('#translate', 'aria-pressed'), 'true');
  assert.equal(await p.getAttribute('#translate', 'title'), 'Show original');
  await shot('tabs-translated');
  await app('home');
  assert.equal(await p.isVisible('#translate'), false);

  // In Hungarian the menu is Hungarian; what websites call themselves is not.
  await open();
  await visit('https://a.example/', 'https://b.example/');
  await p.evaluate(() => { window.app.S.tabs[1].title = 'Home'; window.app.command('set:language', 'hu'); });
  await wait(100);
  await rightClick(0);
  assert.deepStrictEqual(await items(), ['Lap rögzítése', 'Lap némítása', 'Lapcsoport', 'Osztott képernyő', 'Olvasó nézet', 'Fordítás', 'Videó sebessége',
    'Kép a képben', 'QR-kód ehhez az oldalhoz', 'Képernyőkép mentése', 'Lap bezárása']);
  await click('#tabmenu [data-m="group"]');
  assert.deepStrictEqual(await p.locator('#tabmenu [data-m="add"] .label').allTextContents(), ['Home']);
  assert.match(await p.textContent('#tabmenu'), /Lapok hozzáadása/);
  await shot('tabs-group-hu');
  await p.close();
}

// ---- The home sky: the cloud, the back arrow, the downloads button and the planets' menu. ----
// src/ytads.js: ads are gone from what YouTube's player is told, and one that shows anyway is
// muted and run to its end.
async function youtubeAds(browser) {
  const y = await browser.newPage();
  await y.addInitScript(fs.readFileSync(path.join(__dirname, '../../src/ytads.js'), 'utf8'));
  await y.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body: route.request().url().endsWith('.json')
    ? '{"adSlots":[1],"videoDetails":{"id":"v"},"playerResponse":{"playerAds":[1]}}'
    : '<script>var ytInitialPlayerResponse={adPlacements:[1],streamingData:1}</script><div class="html5-video-player ad-showing"><video></video><button class="ytp-skip-ad-button" onclick="window.skipped=true">Skip</button></div>' }));
  await y.goto('https://www.youtube.com/watch');
  assert.deepStrictEqual(await y.evaluate(() => window.ytInitialPlayerResponse), { streamingData: 1 });
  assert.deepStrictEqual(await y.evaluate(async () => (await fetch('/next.json')).json()), { videoDetails: { id: 'v' }, playerResponse: {} });
  await y.waitForFunction(() => window.skipped && document.querySelector('video').muted);
  await y.evaluate(() => document.querySelector('.html5-video-player').classList.remove('ad-showing'));
  await y.waitForFunction(() => !document.querySelector('video').muted);
  await y.goto('https://example.com/');
  assert.deepStrictEqual(await y.evaluate(() => JSON.parse('{"adSlots":[1]}')), { adSlots: [1] }, 'only on YouTube');
  await y.close();
}

async function home(browser, errors) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.addInitScript(fakeApp, WORDS);
  await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await p.goto('http://ff.test/');
  const wait = (ms) => p.waitForTimeout(ms);
  await wait(1200);
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(150); };
  const told = (cmd) => p.evaluate((c) => window.app.S.sent.filter((m) => m[0] === c).map((m) => m[1]), cmd);
  const places = (bar) => p.evaluate((b) => [b, ...[...document.querySelectorAll(b + ' button, ' + b + ' form')].map((e) => e)].map((e) => {
    const r = (typeof e === 'string' ? document.querySelector(e) : e).getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(); }), bar);
  const arrow = (bar) => p.$eval(bar + ' [data-do="back"]', (e) => (e.checkVisibility() ? 'visible' : 'hidden'));

  // The cloud: its layers drift, and hold still with animations off.
  const drifting = () => p.evaluate(() => ['.cloudback', '.cloudwisps'].map((s) => getComputedStyle(document.querySelector(s)).animationName));
  await shot('home-night');
  assert.deepStrictEqual(await drifting(), ['cl-drift', 'cl-wisp']);
  await p.click('#where');
  await p.keyboard.type('moon');
  await wait(300);
  await shot('home-cloud-suggest');
  assert.ok(await p.evaluate(() => { const list = document.getElementById('suggest').getBoundingClientRect(), field = document.getElementById('where').getBoundingClientRect();
    return Math.abs(list.top - field.bottom - 2) < 2; }), 'the list hangs from the field');
  await p.keyboard.press('Escape');
  await p.evaluate(() => { document.activeElement.blur(); document.getElementById('where').value = ''; });
  for (const theme of ['aurora', 'sea', 'sunset', 'fireflies', 'blossom']) { await app('set:theme', theme); await wait(900); await shot('home-' + theme); }
  await app('set:theme', 'night');
  await app('private');
  await wait(1500);
  await shot('home-private');
  await app('close');
  await app('set:motion', 'false');
  assert.deepStrictEqual(await drifting(), ['none', 'none']);
  await app('set:motion', 'true');
  await p.emulateMedia({ reducedMotion: 'reduce' });
  assert.deepStrictEqual(await drifting(), ['none', 'none']);
  await p.emulateMedia({ reducedMotion: 'no-preference' });

  // No arrow where there is nowhere to go, and the bar at the bottom is the smaller for it.
  const forth = (bar) => p.$eval(bar + ' [data-do="forward"]', (e) => (e.checkVisibility() ? 'visible' : 'hidden'));
  const size = () => p.$eval('#bottom .bar', (e) => { const r = e.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.left + r.width / 2)]; });
  assert.deepStrictEqual([await arrow('#bottom'), await forth('#bottom')], ['hidden', 'hidden']);
  await p.keyboard.press('Alt+ArrowLeft');
  assert.deepStrictEqual(await told('back'), []);
  const [narrow, middle] = await size();
  await p.evaluate(() => { window.app.S.settings.shooting_star = false; });
  await app('go', 'https://a.example/');
  assert.deepStrictEqual([await arrow('#top'), await forth('#top')], ['hidden', 'hidden'], 'the first page has nothing before it');
  await wait(900);
  await shot('bar-no-back');
  await app('go', 'https://b.example/');
  assert.equal(await arrow('#top'), 'visible');
  await shot('bar-back');
  await app('home');
  assert.deepStrictEqual([await arrow('#bottom'), await forth('#bottom')], ['hidden', 'visible']);
  const [wider, still] = await size();
  assert.ok(wider > narrow + 30, `the bar grows with an arrow: ${narrow} ${wider}`);
  assert.ok(Math.abs(still - middle) <= 1, 'and stays in the middle');

  // The window has no title bar of its own: three buttons, and the tabs' row moves it.
  for (const [name, asked] of [['Minimize', 'min'], ['Maximize', 'max'], ['Close window', 'close']]) {
    await p.click(`#win [aria-label="${name}"]`);
    await wait(100);
    assert.equal((await told('window')).at(-1), asked);
  }
  await p.mouse.click(300, 20);
  await wait(100);
  assert.equal((await told('window')).at(-1), 'drag');
  await p.mouse.dblclick(300, 20);
  await wait(100);
  assert.equal((await told('window')).at(-1), 'max');
  const moved = (await told('window')).length;
  await p.mouse.click(300, 400);
  await p.click('#tabs .tab');
  await wait(100);
  assert.equal((await told('window')).length, moved, 'nothing else moves the window');

  // The moon opens a private tab, and so does the sun or the moon of the sea and the sunset.
  const privately = async () => (await told('private')).length;
  for (const [theme, moon] of [['night', '#luna .moonhit'], ['blossom', '#luna .moonhit'], ['sea', '.scene.sea .moonhit'], ['sunset', '.scene.sunset .moonhit']]) {
    await app('set:theme', theme);
    await wait(1200);
    const had = await privately();
    await p.locator(moon).last().click();
    await wait(100);
    assert.equal(await privately(), had + 1, theme);
    await wait(900);
    await app('close');
    await wait(300);
  }
  await app('set:theme', 'night');
  await wait(900);

  // Colourblind mode shifts the colours of the home screen itself.
  const filtered = () => p.evaluate(() => getComputedStyle(document.documentElement).filter);
  assert.equal(await filtered(), 'none');
  const usually = await p.screenshot({ clip: { x: 0, y: 200, width: 400, height: 400 } });
  await app('set:colorblind', 'true');
  assert.match(await filtered(), /cbf/);
  await wait(300);
  assert.ok(!usually.equals(await p.screenshot({ clip: { x: 0, y: 200, width: 400, height: 400 } })), 'the sky looks different');
  await shot('home-colourblind');
  await app('set:colorblind', 'false');

  // Downloads: a button beside the shield, showing how far they are.
  const button = () => p.$eval('#bottom .dlbtn', (e) => [e.previousElementSibling.className.includes('shield'), e.classList.contains('busy'), e.classList.contains('done'), e.getAttribute('aria-label'), e.style.getPropertyValue('--part')]);
  assert.deepStrictEqual(await button(), [true, false, false, 'Downloads', '']);
  await p.evaluate(() => { window.app.S.downloading = { busy: 2, part: 40, done: false }; window.app.show(); });
  assert.deepStrictEqual(await button(), [true, true, false, 'Downloads, 2 running', '40']);
  await shot('download-running');
  await app('set:language', 'hu');
  assert.equal((await button())[3], 'Letöltések, 2 folyamatban');
  await app('set:language', 'en');
  await p.evaluate(() => { window.app.S.downloading = { busy: 0, part: null, done: true }; window.app.show(); });
  assert.deepStrictEqual(await button(), [true, false, true, 'Downloads, finished', '']);
  await shot('download-done');
  await p.click('#bottom .dlbtn');
  await wait(400);
  assert.deepStrictEqual((await told('panel')).at(-1), 'downloads');
  assert.match(await p.textContent('#panel'), /No downloads yet/);
  await p.keyboard.press('Escape');
  await wait(200);
  await p.evaluate(() => { window.app.S.downloading = null; window.app.show(); });

  // A right click on a planet, or the menu key, chooses which planet it is.
  const ball = '.planet[data-url="youtube.com"] .ball';
  const surface = () => p.$eval(ball, (e) => e.querySelector('.pl-new > circle:nth-of-type(4)').getAttribute('fill'));
  const usual = await surface();
  const checked = () => p.$$eval('#tabmenu [aria-checked="true"]', (all) => all.map((e) => e.textContent.trim()));
  await p.click(ball, { button: 'right', force: true });
  await wait(300);
  assert.equal(await p.$$eval('#tabmenu .looks button', (b) => b.length), 10);
  assert.deepStrictEqual(await checked(), ['Automatic']);
  assert.equal(await p.evaluate(() => document.activeElement.textContent.trim()), 'Automatic');
  await shot('planet-menu');
  await p.keyboard.press('ArrowRight');
  await p.keyboard.press('ArrowDown');
  assert.equal(await p.evaluate(() => document.activeElement.textContent.trim()), 'Saturn');
  await p.keyboard.press('Enter');
  await wait(300);
  assert.deepStrictEqual((await told('planet')).at(-1), 'youtube.com saturn');
  assert.equal(await p.isVisible('#tabmenu'), false);
  assert.equal(await surface(), '#d9b566');
  assert.equal(await p.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Open YouTube', 'focus stays on the planet');
  for (const key of ['Shift+F10', 'ContextMenu']) {
    await p.keyboard.press(key);
    await wait(200);
    assert.deepStrictEqual(await checked(), ['Saturn'], key);
    await p.keyboard.press('Escape');
    assert.equal(await p.isVisible('#tabmenu'), false);
    assert.equal(await p.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Open YouTube');
  }
  // Every look draws, and the menu fits a small window, in Hungarian too.
  for (const [i, look] of ['mercury', 'venus', 'earth', 'mars', 'jupiter', 'uranus', 'neptune', 'pluto'].entries()) await app('planet', ['youtube.com', 'tiktok.com', 'instagram.com', 'roblox.com', 'wikipedia.org'][i % 5] + ' ' + look);
  await app('add', 'a.org'); await app('add', 'b.org'); await app('add', 'c.org');
  for (const [site, look] of [['youtube.com', 'mercury'], ['tiktok.com', 'venus'], ['instagram.com', 'earth'], ['roblox.com', 'mars'], ['wikipedia.org', 'jupiter'], ['a.org', 'uranus'], ['b.org', 'neptune'], ['c.org', 'pluto']]) await app('planet', `${site} ${look}`);
  await wait(1600);
  await shot('planet-looks');
  await app('set:language', 'hu');
  await p.setViewportSize({ width: 760, height: 520 });
  await wait(600);
  await p.click(ball, { button: 'right', force: true });
  await wait(400);
  await shot('planet-menu-760-hu');
  assert.ok(await p.evaluate(() => { const m = document.getElementById('tabmenu'), r = m.getBoundingClientRect();
    return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && m.scrollWidth <= m.clientWidth && [...m.querySelectorAll('.looks span')].every((s) => s.scrollWidth <= s.parentElement.clientWidth); }));
  await p.click('#tabmenu [data-arg="auto"]');
  await app('set:language', 'en');
  await wait(300);
  assert.equal(await surface(), usual);
  await p.click(ball, { button: 'right', force: true });
  await p.click('#tabmenu [data-m="delete"]');
  await wait(900);
  assert.deepStrictEqual((await told('remove')).at(-1), 'youtube.com');
  await p.close();
}

// ---- Languages: every screen is in the chosen one, and nothing overflows in any ----
async function languages(browser, errors) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.addInitScript(fakeApp, WORDS);
  await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await p.goto('http://ff.test/');
  await p.waitForTimeout(500);
  const wait = (ms) => p.waitForTimeout(ms);
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(60); };
  const set = async (change) => { await p.evaluate((change) => { Object.assign(window.app.S, change); window.app.show(); }, change); await wait(60); };

  // Something for every list to show.
  await p.evaluate(() => { const { S, command } = window.app; S.settings.shooting_star = false; S.settings.motion = false;
    command('go', 'https://a.example/'); command('bookmark', ''); command('new', ''); command('go', 'https://b.example/');
    S.downloads = ['running', 'paused', 'done', 'failed', 'cancelled'].map((state, i) => ({ id: i + 1, name: i ? 'a.zip' : '', received: 2500000, total: 10000000, state, resume: state === 'paused' }));
    S.downloading = { busy: 2, part: 40, done: false }; command('new', ''); });
  await wait(300);

  // Each screen, by name, and how to get there from the last.
  const home = async () => { await app('panel', ''); await p.keyboard.press('Escape'); const id = await p.evaluate(() => window.app.S.tabs.find((t) => !t.url && !t.settings)?.id);
    if (id) await app('pick', id); else await app('new'); };
  const page = async () => { await home(); await app('pick', await p.evaluate(() => window.app.S.tabs.find((t) => t.url === 'https://b.example/').id)); };
  const panel = (name) => async () => { await page(); await app('panel', name); };
  const section = (name) => async () => { await home(); await app('settings', name); };
  const SCREENS = {
    home,
    'planet-menu': async () => { await home(); await p.click('.planet[data-url] .ball', { button: 'right', force: true }); },
    'add-site': async () => { await home(); await p.click('#planets [data-do="add"]', { force: true }); },
    'tab-menu': async () => { await page(); await p.locator('#tabs .tab').nth(0).click({ button: 'right' }); },
    'tab-group': async () => { await page(); await p.locator('#tabs .tab').nth(0).click({ button: 'right' }); await p.click('#tabmenu [data-m="group"]'); },
    suggest: async () => { await home(); await p.fill('#where', 'a'); await wait(100); },
    menu: async () => { await panel('menu')(); },
    update: async () => { await set({ update: '9.9.9', updateState: 'ready' }); await panel('update')(); },
    downloads: panel('downloads'), bookmarks: panel('bookmarks'), history: panel('history'), privacy: panel('privacy'),
    'passwords-none': panel('passwords'),
    'passwords-open': async () => { await app('pwcreate', 'a long one'); if (!(await p.evaluate(() => window.app.S.logins.length))) await app('pwadd', JSON.stringify({ site: 'b.example', user: '', password: 'x' })); await panel('passwords')(); },
    'passwords-locked': async () => { await app('pwlock'); await panel('passwords')(); },
    ...Object.fromEntries(['look', 'search', 'privacy', 'passwords', 'tabs', 'shortcuts', 'extensions', 'about'].map((s) => ['settings-' + s, section(s)])),
  };
  const go = async (name) => { await p.keyboard.press('Escape'); await set({ update: null, updateState: null }); await SCREENS[name](); await wait(250); };

  // Every screen, with each word of the dictionary marked: what is left unmarked was never
  // looked up. Then only names, addresses, numbers and units may be left.
  const marked = (v) => (typeof v === 'string' ? `\u27e6${v}\u27e7` : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, marked(x)])));
  await p.evaluate((words) => window.ff.words('en', words), Object.fromEntries(Object.entries(WORDS.en).map(([k, v]) => [k, marked(v)])));
  const unmarked = () => p.evaluate(() => {
    const texts = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode());) if (!n.parentElement.closest('script,style,svg') && n.parentElement.checkVisibility()) texts.push(n.data);
    for (const e of document.querySelectorAll('[title],[aria-label],[placeholder],svg title')) if (e.checkVisibility())
      texts.push(e.title, e.getAttribute('aria-label'), e.getAttribute('placeholder'));
    return texts.filter(Boolean).map((text) => { let rest = text, was;
      do { was = rest; rest = rest.replace(/\u27e6[^\u27e6\u27e7]*\u27e7/g, ''); } while (rest !== was);
      return rest; });
  });
  // Names of the person's sites and files, of other programs and of languages; units.
  const NAMES = new RegExp('https?://[^ ]*|\\b[\\w-]+\\.(example|com|org|zip|pdf|json|csv|html)\\b|A <b>bad</b> name|<b>marked</b>|socks5|'
    + 'a weather|a news|Brave Search|Featherfall|YouTube|TikTok|Instagram|Roblox|Wikipedia|DuckDuckGo|Startpage|Brave|Google|Bing|Qwant|Ecosia|GitHub|Windows|Bitwarden|Microsoft|WebView2|'
    + 'Opera GX|Opera|Chrome|Edge|Firefox|Vivaldi|Safari|Arc|Zen|' + Object.values(NAMED).join('|').replace(/[()]/g, '\\$&')
    + '|\\b([KMG]B|Ctrl|Shift|M|T|L|D|[0-9]+ ?(sec|min|minute|hour|second|hr)s?|minutes?|hours?|seconds?|QR)\\b', 'g');
  const missed = new Set();
  for (const name of Object.keys(SCREENS)) {
    await go(name);
    for (const rest of await unmarked()) if (/\p{L}{2}/u.test(rest.replace(NAMES, ''))) missed.add(`${name}: ${rest.trim()}`);
  }
  assert.deepStrictEqual([...missed], [], 'every word on screen comes from the dictionary');

  // The language is chosen in Look, by its own name, and takes effect at once.
  await set({ worded: '' });
  await go('settings-look');
  const chooser = '#settings select[data-set="language"]';
  assert.deepStrictEqual(await p.$$eval(chooser + ' option', (all) => all.map((o) => [o.value, o.textContent, o.lang])),
    Object.entries(NAMED).map(([code, name]) => [code, name, code]));
  for (const code of ['ru', 'ja', 'hu', 'en']) {
    await p.focus(chooser);
    await p.selectOption(chooser, code);
    await wait(150);
    assert.deepStrictEqual((await p.evaluate(() => window.app.S.sent.at(-1))), ['set:language', code]);
    assert.equal(await p.evaluate(() => document.documentElement.lang), code);
    assert.equal(await p.locator('#settings nav button').first().textContent(), WORDS[code].Look);
    assert.equal(await p.evaluate(() => document.activeElement.dataset.set), 'language', 'focus stays on the chooser');
  }
  // Numbers, sizes and counts go by the language.
  await app('set:language', 'de');
  await go('downloads');
  assert.match(await p.textContent('#dls'), /2,5 MB von 10,0 MB/);
  await app('set:language', 'pl');
  const running = async (n) => { await set({ downloading: { busy: n, part: 1, done: false } }); return p.getAttribute('#bottom .dlbtn', 'aria-label'); };
  await home();
  assert.deepStrictEqual([await running(1), await running(2), await running(5)], ['Pobrane, trwa 1', 'Pobrane, trwają 2', 'Pobrane, trwa 5']);

  // Nothing spills out of its button or panel, or out of the window.
  const spills = () => p.evaluate(() => {
    const wrong = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode());) {
      const e = n.parentElement;
      // Names from websites may be cut short.
      if (!n.data.trim() || e.closest('script,style,svg,.theirs,#tabs .t,#planets,#suggest,.login') || !e.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
      // Words only a screen reader gets are kept in a box of one pixel.
      let hidden = false;
      for (let at = e; at; at = at.parentElement) if (at.getBoundingClientRect().width <= 1.5 && getComputedStyle(at).overflow !== 'visible') hidden = true;
      if (hidden) continue;
      const range = document.createRange(); range.selectNodeContents(n);
      const box = e.closest('button,select,label,.row,.opt,#panel,#tabmenu,#settings,.bar');
      for (const r of range.getClientRects()) {
        if (!r.width) continue;
        const b = box?.getBoundingClientRect();
        if (r.left < -1 || r.right > innerWidth + 1) wrong.push('out of the window: ' + n.data);
        else if (b && (r.left < b.left - 1 || r.right > b.right + 1 || (box.matches('button') && (r.top < b.top - 2 || r.bottom > b.bottom + 2)))) wrong.push('out of its box: ' + n.data);
      }
      for (let at = e; at && at !== box?.parentElement; at = at.parentElement) {
        const s = getComputedStyle(at);
        if (s.overflowX !== 'visible' && s.display !== 'inline' && at.scrollWidth > at.clientWidth + 1) { wrong.push('cut short: ' + n.data); break; }
      }
    }
    for (const e of document.querySelectorAll('#panel,#tabmenu,#settings,#settings .spage')) if (e.checkVisibility() && e.scrollWidth > e.clientWidth + 1) wrong.push('scrolls sideways: ' + (e.id || e.className));
    return [...new Set(wrong)];
  });
  const LOOKED = ['de', 'ru', 'uk', 'ja', 'zh-CN', 'ko', 'fr', 'tr'];
  const found = [];
  const check = async (what) => { for (const w of await spills()) found.push(`${what}: ${w}`); };
  for (const [width, height] of [[1280, 860], [760, 520]]) {
    await p.setViewportSize({ width, height });
    for (const code of Object.keys(WORDS)) {
      await app('set:language', code);
      for (const name of Object.keys(SCREENS)) {
        await go(name);
        await check(`${code} ${width} ${name}`);
        if (LOOKED.includes(code) && ['home', 'menu', 'tab-menu', 'planet-menu', 'passwords-none', 'settings-look', 'settings-privacy', 'settings-tabs'].includes(name)) await shot(`lang-${code}-${width}-${name}`);
      }
    }
    for (const layout of ['chrome', 'edge', 'firefox', 'brave', 'opera', 'operagx']) {
      await app('set:layout', layout);
      for (const code of ['de', 'ru']) {
        await app('set:language', code);
        for (const name of ['home', 'menu', 'tab-menu', 'settings-look']) { await go(name); await check(`${code} ${width} ${layout} ${name}`); await shot(`lang-${code}-${width}-${layout}-${name}`); }
      }
      await app('set:layout', 'featherfall');
    }
  }
  // One line for each text: the first place it spills, and how many there are.
  const spilt = new Map();
  for (const f of found) { const [at, ...rest] = f.split(': '), key = rest.join(': '), had = spilt.get(key); spilt.set(key, had ? [had[0], had[1] + 1] : [at, 1]); }
  assert.deepStrictEqual([...spilt].map(([what, [at, n]]) => `${what} (${at}, ${n} times)`), [], 'nothing overflows');
  await p.close();
}

// ---- Layouts: the tabs, bars and buttons as in other browsers ----
async function layouts(browser, errors) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.addInitScript(fakeApp, WORDS);
  await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await p.goto('http://ff.test/');
  const wait = (ms) => p.waitForTimeout(ms);
  await wait(500);
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(80); };
  const last = () => p.evaluate(() => window.app.S.sent.filter((m) => !['suggest', 'hole', 'lookup'].includes(m[0])).at(-1));
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  // A stand-in for the web page, where the app would put it: the pictures show the whole window.
  const pageShot = async (name, box) => { if (!shots) return;
    await p.evaluate((b) => { const e = document.createElement('div'); e.id = 'stand-in'; e.textContent = 'web page';
      e.style.cssText = `position:fixed;z-index:1;left:${b[0]}px;top:${b[1]}px;width:${b[2]}px;height:${b[3]}px;background:#f4f4f6;color:#888;display:flex;align-items:center;justify-content:center`; document.body.append(e); }, box);
    await shot(name);
    await p.evaluate(() => document.getElementById('stand-in').remove());
  };
  // Where src/look.rs puts a page: the same numbers, checked against the page's in its tests.
  const where = (vertical) => p.evaluate((vertical) => { const css = getComputedStyle(document.body), n = (k) => parseFloat(css.getPropertyValue(k));
    const l = n('--sl') + n('--gap') + (vertical ? 220 : 0), t = (vertical ? 0 : n('--strip')) + n('--bh');
    return [l, t, innerWidth - l - n('--sr') - n('--gap'), innerHeight - t - n('--gap')]; }, vertical);
  // Everything that can be pressed outside the page is in the window, off the page, and on top of nothing else.
  const chrome = (page) => p.evaluate((page) => {
    const found = [...document.querySelectorAll('#tabs .tab, #tabs > .ib, #top .ib, #top .shield, #addr, #side .ib, #corner .ib')]
      .filter((e) => e.offsetWidth && getComputedStyle(e).visibility !== 'hidden').map((e) => [e.id || e.getAttribute('aria-label') || e.className, e, e.getBoundingClientRect()]);
    const wrong = [];
    for (const [i, [name, e, r]] of found.entries()) {
      if (r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) wrong.push(name + ' leaves the window');
      if (page && r.left < page[0] + page[2] - 1 && r.right > page[0] + 1 && r.top < page[1] + page[3] - 1 && r.bottom > page[1] + 1) wrong.push(name + ' lies under the page');
      for (const [other, f, q] of found.slice(i + 1)) if (!e.contains(f) && !f.contains(e) && r.left < q.right - 3 && r.right > q.left + 3 && r.top < q.bottom - 3 && r.bottom > q.top + 3) wrong.push(name + ' over ' + other);
    }
    return wrong;
  }, page);
  const inside = (sel) => p.evaluate((sel) => [...document.querySelectorAll(sel)].every((e) => { const r = e.getBoundingClientRect(), room = document.getElementById('room').getBoundingClientRect();
    return r.left >= room.left - 2 && r.right <= room.right + 2 && r.top >= room.top - 2 && r.bottom <= room.bottom + 2; }), sel);
  const holed = async (sel) => { await wait(400);
    const [box, got] = await p.evaluate((sel) => { const r = document.querySelector(sel).getBoundingClientRect(); return [[r.left, r.top, r.width, r.height], window.app.S.hole || '']; }, sel);
    got.split(' ').slice(0, 4).forEach((v, i) => assert.ok(Math.abs(v - box[i]) <= 1, `${sel}: hole ${got}, popup ${box.map(Math.round)}`));
    assert.ok(box[0] >= 0 && box[1] >= 0 && box[0] + box[2] <= (await p.viewportSize()).width + 1 && box[1] + box[3] <= (await p.viewportSize()).height + 1, sel + ' in the window: ' + box); };

  await app('settings', 'look');
  assert.deepStrictEqual(await p.locator('[data-pick^="layout:"]').allTextContents(), ['Featherfall', 'Chrome', 'Edge', 'Firefox', 'Brave', 'Opera', 'Opera GX']);
  assert.equal(await p.getAttribute('[data-pick="layout:featherfall"]', 'aria-pressed'), 'true');
  await p.click('[data-pick="layout:opera"]');
  await wait(300);
  assert.deepStrictEqual(await last(), ['set:layout', 'opera']);
  assert.equal(await p.getAttribute('[data-pick="layout:opera"]', 'aria-pressed'), 'true');
  await app('set:layout', 'featherfall');
  assert.equal(await p.locator('#side .ib, #corner .ib').count(), 0);
  assert.equal(await p.isVisible('#side'), false);
  await app('close');

  const seen = new Set();
  for (const layout of ['featherfall', 'chrome', 'edge', 'firefox', 'brave', 'opera', 'operagx']) {
    const own = layout === 'featherfall';
    await p.setViewportSize({ width: 1280, height: 860 });
    await app('set:layout', layout);
    await p.evaluate(() => { const { S, show } = window.app; S.settings.shooting_star = false; S.panel = ''; S.hole = ''; for (let i = S.tabs.length; i > 0; i--) window.app.command('close', ''); });
    await wait(1600);
    await shot(`${layout}-home`);
    assert.equal(await p.isVisible('#top'), !own, layout + ': the toolbar on the home screen');
    assert.equal(await p.isVisible('#bottom .bar'), own, layout + ': the bar at the bottom');
    if (!own) {
      assert.equal(await inside('#planets .planet svg, #cloud'), true, layout + ': the home screen fits');
      assert.deepStrictEqual(await chrome(), [], layout + ' home');
      // The address bar works on the home screen too.
      await p.fill('#addr', 'example.org');
      await p.press('#addr', 'Enter');
      await wait(150);
      assert.deepStrictEqual(await last(), ['go', 'example.org']);
      await app('home');
      await wait(300);
      await p.keyboard.press('Control+l');
      assert.equal(await p.evaluate(() => document.activeElement.id), 'addr', layout + ': Ctrl+L');
      await p.evaluate(() => document.activeElement.blur());
      // Thirty tabs and more share the row: every one of them, and the button for another.
      await p.evaluate(() => { for (let i = 0; i < 30; i++) window.app.command('new', ''); });
      await wait(900);
      const crowd = await p.evaluate(() => { const all = [...document.querySelectorAll('#tabs > .tab, #tabs > .ib')].map((e) => e.getBoundingClientRect());
        return [all.length, Math.min(...all.map((r) => r.width)) > 12, Math.max(...all.map((r) => r.right)) <= innerWidth, new Set(all.slice(0, -1).map((r) => Math.round(r.top))).size]; });
      assert.ok(crowd[0] >= 32 && crowd[1] && crowd[2] && crowd[3] === 1, layout + ': thirty tabs in one row ' + crowd);
      await shot(`${layout}-thirty-tabs`);
      await p.evaluate(() => { for (let i = 0; i < 30; i++) window.app.command('close', ''); });
      await wait(900);
      const x = (sel) => p.$eval(sel, (e) => e.getBoundingClientRect().left);
      assert.ok(await x('#top .shield') > await x('#addr') + 100, layout + ': the shield is at the right');
      assert.ok(await x('#top .dlbtn') > await x('#top .shield'), layout + ': and the downloads after it');
      assert.equal(await p.locator('#side [data-do="panel:downloads"]').count(), 0, layout);
      const round = () => p.evaluate(() => ['#addr', '#tabs .tab'].map((sel) => getComputedStyle(document.querySelector(sel)).borderRadius).join(' | '));
      const full = await round();
      await app('set:corners', '0');
      assert.notEqual(await round(), full, layout + ': the corners can be made square');
      await app('set:corners', '32');
    }
    await app('go', 'https://a.example/');
    await app('new');
    await app('go', 'https://a-very-long-name.example/' + 'long/'.repeat(30));
    await app('new');
    await app('private');
    await app('go', 'https://private.example/');
    await app('pick', await p.evaluate(() => window.app.S.tabs[0].id));
    await wait(1600);
    const box = own ? [24, 138, 1232, 706] : await where(false);
    if (!own) assert.deepStrictEqual(await chrome(box), [], layout + ' page');
    seen.add(await p.evaluate(() => JSON.stringify([...document.querySelectorAll('#tabs, #tabs .tab, #addr, #top .ib, #side, #corner')].map((e) => { const r = e.getBoundingClientRect(); return [r.left | 0, r.top | 0, r.width | 0, r.height | 0, getComputedStyle(e).borderRadius]; }))));
    await pageShot(`${layout}-page`, box);
    // Every button of the side bar and the corner asks for what it says.
    for (const d of await p.locator('#side .ib, #corner .ib').evaluateAll((l) => l.map((e) => e.dataset.do))) {
      await p.click(`:is(#side,#corner) [data-do="${d}"]`);
      await wait(200);
      const i = d.indexOf(':'), [cmd, arg] = d.startsWith('set:') ? [d.slice(0, d.lastIndexOf(':')), d.slice(d.lastIndexOf(':') + 1)] : i < 0 ? [d, ''] : [d.slice(0, i), d.slice(i + 1)];
      assert.deepStrictEqual(await last(), [cmd, arg], `${layout}: ${d}`);
      await p.evaluate(() => { const { S, command } = window.app; S.settings.vertical_tabs = false; S.panel = '';
        const s = S.tabs.find((t) => t.settings); if (s) command('close', String(s.id));
        if (!S.tabs.find((t) => t.id === S.current).url) command('close', ''); command('pick', String(S.tabs[0].id));
        if (!S.tabs[0].url) command('go', 'https://a.example/'); });
      await wait(200);
    }
    // The menu, the tab menu and suggestions are cut out of the page they lie over.
    const menuButton = `${['opera', 'operagx'].includes(layout) ? '#side' : '#top'} [data-do="panel:menu"]`;
    await p.click(menuButton);
    await wait(500);
    const panel = await p.locator('#panel').boundingBox();
    if (['opera', 'operagx'].includes(layout)) assert.ok(panel.x < 80, layout + ': the menu opens beside the side bar');
    else assert.ok(panel.x > 800, layout + ': the menu opens at the right');
    await shot(`${layout}-menu`);
    await p.click(menuButton);
    await wait(200);
    assert.equal(await p.isVisible('#panel'), false, layout + ': and closes');
    await p.locator('#tabs .tab').first().click({ button: 'right' });
    await holed('#tabmenu');
    await p.keyboard.press('Escape');
    await p.fill('#addr', 'exam');
    await holed('#suggest');
    await p.evaluate(() => document.activeElement.blur());
    // Tabs are dragged along the row.
    const first = await p.evaluate(() => window.app.S.tabs[0].id), from = await p.locator('#tabs .tab').first().boundingBox(), to = await p.locator('#tabs .tab').nth(2).boundingBox();
    await p.mouse.move(from.x + 20, from.y + from.height / 2);
    await p.mouse.down();
    await p.mouse.move(to.x + to.width - 3, to.y + to.height / 2, { steps: 6 });
    await p.mouse.up();
    await wait(200);
    assert.deepStrictEqual(await last(), ['tabmove', first + ' 2'], layout);
    // A group, a split screen and tabs down the side.
    await p.evaluate(() => { const { S, command } = window.app, [a, b] = S.tabs; command('pick', String(a.id)); command('group', a.id + ' green'); command('namegroup', a.id + ' School'); command('split', String(b.id)); });
    await app('set:vertical_tabs', 'true');
    await wait(1600);
    if (!own) assert.deepStrictEqual(await chrome(await where(true)), [], layout + ' tabs down the side');
    await pageShot(`${layout}-side-tabs`, own ? [220, 78, 1036, 766] : await where(true));
    await app('set:vertical_tabs', 'false');
    await app('split', '');
    // The settings tab stands where a page would.
    await app('settings', 'look');
    await wait(1400);
    if (!own) assert.deepStrictEqual((await p.locator('#settings').boundingBox()), await p.locator('#room').boundingBox(), layout + ': settings');
    await shot(`${layout}-settings`);
    // The smallest window, with a full row of tabs.
    await p.setViewportSize({ width: 760, height: 520 });
    await p.evaluate(() => { for (let i = 0; i < 12; i++) window.app.command('new', ''); window.app.command('go', 'https://small.example/'); });
    await wait(1600);
    const small = own ? [24, 138, 712, 366] : await where(false);
    if (!own) assert.deepStrictEqual(await chrome(small), [], layout + ' small window');
    await pageShot(`${layout}-small-page`, small);
    await p.click(menuButton);
    await wait(500);
    const menu = await p.locator('#panel').boundingBox();
    assert.ok(menu.x >= 0 && menu.y >= 0 && menu.x + menu.width <= 761 && menu.y + menu.height <= 521, layout + ': the menu in the small window');
    await shot(`${layout}-small-menu`);
    await p.click(menuButton);
    await app('home');
    await wait(1600);
    if (!own) assert.equal(await inside('#planets .planet svg, #cloud'), true, layout + ': the small home screen fits');
    await shot(`${layout}-small-home`);
  }
  assert.equal(seen.size, 7, 'every layout looks different');
  await p.close();
}

(async () => {
  const browser = await chromium.launch();
  await youtubeAds(browser);
  const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.addInitScript(fakeApp, WORDS);
  await page.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await page.goto('http://ff.test/');

  const wait = (ms) => page.waitForTimeout(ms);
  const shot = async (name) => shots && page.screenshot({ path: path.join(shots, name + '.png') });
  const click = async (sel) => { await page.click(sel, { force: true }); await wait(60); };
  // A click where a person would click: fails if something else lies on top.
  const press = async (sel) => { await page.hover(sel, { force: true }); await page.click(sel, { timeout: 4000 }); await wait(60); }; // hovering stops the bobbing
  const last = () => page.evaluate(() => window.app.S.sent.at(-1));
  const count = (sel) => page.locator(sel).count();
  const visible = (sel) => page.locator(sel).first().isVisible();
  const menu = async () => { if (!(await visible('#panel'))) await click('#tabs ~ #stage #bottom [data-do="panel:menu"], #top:not([hidden]) [data-do="panel:menu"]'); await wait(400); };
  const inWindow = async (sel) => {
    const out = await page.evaluate((sel) => [...document.querySelectorAll(sel)].filter((e) => e.offsetParent || getComputedStyle(e).position === 'fixed')
      .map((e) => [e, e.getBoundingClientRect()]).filter(([, r]) => r.width && (r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1))
      .map(([e, r]) => `${e.id || e.className}: ${r.left | 0},${r.top | 0} ${r.right | 0},${r.bottom | 0}`), sel);
    assert.deepStrictEqual(out, [], 'outside the window: ' + sel);
  };

  await wait(500);
  assert.equal(await count('#planets .planet'), 6);
  assert.equal(await count('#tabs .tab'), 1);
  await shot('home');

  // The menu button: three short lines, grey and a little see-through, in both bars and any theme.
  const menuIcons = () => page.evaluate(() => [...document.querySelectorAll('button[data-do="panel:menu"]')].map((b) => {
    const svg = b.querySelector('svg'), style = svg && getComputedStyle(svg);
    return svg && [b.textContent.trim(), svg.getAttribute('width'), svg.querySelector('path').getAttribute('d').split('M').length - 1, style.color, style.opacity];
  }));
  const threeGreyLines = Array(2).fill(['', '20', 3, 'rgb(160, 160, 160)', '0.9']);
  assert.deepStrictEqual(await menuIcons(), threeGreyLines);
  await page.evaluate(() => window.app.command('set:theme', 'blossom'));
  assert.deepStrictEqual(await menuIcons(), threeGreyLines);
  await page.evaluate(() => window.app.command('set:theme', 'night'));

  // The look: its own letters, and a moon that keeps clear of the planets.
  assert.deepStrictEqual(await page.evaluate(async () => { await document.fonts.ready;
    return [...document.fonts].filter((f) => f.family.replace(/['"]/g, '') === 'Outfit' && f.status === 'loaded').length > 0 && getComputedStyle(document.body).fontFamily.startsWith('Outfit'); }), true);
  const moonClear = () => page.evaluate(() => { const m = document.getElementById('luna').getBoundingClientRect();
    const hit = (r) => r.left < m.right && r.right > m.left && r.top < m.bottom && r.bottom > m.top;
    return m.width > 40 && m.right <= innerWidth && m.top >= 0 && ![...document.querySelectorAll('#planets .ball svg, #cloud, #bottom .bar')].some((e) => hit(e.getBoundingClientRect())); });
  for (const [width, height] of [[1280, 860], [760, 560], [1920, 1040]]) {
    await page.setViewportSize({ width, height });
    await wait(300);
    assert.equal(await moonClear(), true, `the moon at ${width}x${height}`);
  }
  await page.setViewportSize({ width: 1280, height: 860 });

  // Each site's own icon: the first letter until it arrives, nothing but data pictures, no planet rebuilt for it.
  const yt = '[data-url="youtube.com"] .face';
  assert.equal(await page.textContent(yt), 'Y');
  await page.evaluate(() => { window.ball = document.querySelector('[data-url="youtube.com"]');
    const c = document.createElement('canvas'); c.width = c.height = 32; const g = c.getContext('2d'); g.fillStyle = '#e33'; g.fillRect(0, 0, 32, 32);
    window.icon = c.toDataURL(); window.app.S.icons = { 'youtube.com': window.icon, 'tiktok.com': 'https://evil.example/x.png', 'roblox.com': 'data:image/png;base64,AAAA' };
    window.app.show(); });
  await wait(300);
  assert.equal(await page.evaluate(() => window.ball.isConnected && window.ball.querySelector('image.favicon').getAttribute('href') === window.icon), true);
  assert.equal(await page.isVisible(yt + ' text'), false);
  assert.equal(await count('[data-url="tiktok.com"] .favicon'), 0);
  assert.equal(await page.isVisible('[data-url="roblox.com"] .face text'), true, 'a broken picture leaves the letter');
  await shot('icons');
  assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector('image.favicon')).clipPath), 'none', 'a site picture is shown as it is');
  await page.evaluate(() => { window.app.S.icons = {}; window.app.show(); });
  assert.equal(await page.isVisible(yt + ' text'), true);
  await page.evaluate(() => { window.app.S.icons = { 'youtube.com': window.icon, 'en.wikipedia.org': window.icon }; window.app.show(); });

  // Shortcuts: add to nine, the ninth takes Add's place; delete one and Add returns.
  await press('[aria-label="Add a site"]');
  await press('#cloud');
  assert.equal(await visible('#adder'), false, 'a click elsewhere closes the add form');
  for (const name of ['reddit', 'https://www.github.com/', 'news.bbc.co.uk', 'en.example.org']) {
    await click('[aria-label="Add a site"]');
    await page.fill('#newsite', name);
    await page.press('#newsite', 'Enter');
    await wait(1400);
  }
  assert.equal(await count('#planets .planet'), 9);
  assert.equal(await count('[aria-label="Add a site"]'), 0);
  assert.equal(await count('[aria-label="Open Bbc"]'), 1);
  assert.equal(await count('[aria-label="Open Example"]'), 1);
  await shot('nine');
  await page.hover('[aria-label="Open Instagram"]', { force: true });
  await wait(300);
  await click('[aria-label="Delete Instagram"]');
  await wait(1500);
  assert.equal(await count('[aria-label="Add a site"]'), 1);
  assert.equal(await count('#planets .planet'), 9);
  assert.equal(await count('#effects > *'), 0, 'stardust is swept up');

  // The three-lines menu is short: what is used all the time, and the two blockers apart.
  const labels = () => page.evaluate(() => [...document.querySelectorAll('#panel .row')].map((r) => r.querySelector('span').textContent));
  const MENU = ['New private tab', 'Bookmarks', 'History', 'Downloads', 'Ad blocker', 'Tracker blocker', 'Settings'];
  const orbless = () => page.evaluate(() => [...document.querySelectorAll('#panel .row')].filter((r) => !r.querySelector('.orb svg')).map((r) => r.textContent));
  const settingsNow = (...names) => page.evaluate((n) => n.map((k) => window.app.S.settings[k]), names);
  await menu();
  assert.deepStrictEqual(await labels(), MENU);
  assert.deepStrictEqual(await orbless(), [], 'every menu row has its icon');
  await shot('menu');
  await page.evaluate(() => { window.row = document.querySelector('#panel .row'); window.row.focus(); window.app.S.memory = 333; window.app.show(); });
  assert.equal(await page.evaluate(() => window.row.isConnected && document.activeElement === window.row), true, 'memory does not redraw the menu');
  assert.equal(await page.textContent('#bottom .ram'), '333 MB');
  await inWindow('#panel');
  // Each blocker has a switch of its own.
  await press('#panel [data-do="set:blocker:false"]');
  assert.deepStrictEqual(await settingsNow('blocker', 'trackers'), [false, true]);
  await press('#panel [data-do="set:trackers:false"]');
  assert.deepStrictEqual(await settingsNow('blocker', 'trackers'), [false, false]);
  assert.equal(await page.getAttribute('#panel [data-do="set:trackers:true"]', 'role'), 'switch');
  assert.equal(await page.getAttribute('#panel [data-do="set:trackers:true"]', 'aria-checked'), 'false');
  await press('#panel [data-do="set:blocker:true"]');
  await press('#panel [data-do="set:trackers:true"]');
  await press('#panel [data-do="panel:downloads"]');
  await press('#panel [data-do="downloads"]');
  assert.deepStrictEqual(await last(), ['downloads', '']);
  await press('#panel [data-do="panel:menu"]');

  // ---- Settings: a page of its own ----
  const settingsPage = async (section = '') => { await page.evaluate((s) => window.app.command('settings', s), section); await wait(300); };
  const leaveSettings = async () => { await page.evaluate(() => window.app.command('close', '')); await wait(300); };
  const words = () => page.textContent('#settings');
  const switchOn = (name) => page.getAttribute(`#settings [data-sw="${name}"]`, 'aria-checked');
  await press('#panel [data-do="settings"]');
  assert.deepStrictEqual(await last(), ['settings', '']);
  await wait(400);
  assert.equal(await visible('#settings'), true);
  assert.equal(await visible('#panel'), false, 'the menu closes');
  assert.equal(await visible('#top'), true, 'the bar stays');
  assert.equal(await visible('#cloud'), false);
  assert.equal(await visible('#star'), false, 'there is no page to bookmark');
  assert.equal(await page.textContent('#tabs .tab.on .t'), 'Settings');
  assert.equal(await count('#tabs .tab.on .mini svg path'), 1, 'a settings tab has a gear');
  assert.deepStrictEqual(await page.evaluate(() => [...document.querySelectorAll('#settings nav button')].map((b) => b.textContent.trim())),
    ['Look', 'Search', 'Privacy', 'Passwords', 'Tabs', 'Shortcuts', 'Extensions and downloads', 'About']);
  assert.equal(await page.getAttribute('#settings nav [aria-current]', 'data-do'), 'section:look');
  await press('#settings [data-do="section:privacy"]');
  assert.deepStrictEqual(await last(), ['section', 'privacy']);
  assert.equal(await page.getAttribute('#settings nav [aria-current]', 'data-do'), 'section:privacy');
  assert.equal(await page.textContent('#settings h1'), 'Privacy');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.do), 'section:privacy', 'focus stays on the section list');
  await settingsPage('tabs');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.do), 'section:tabs', 'a section opened from elsewhere takes the focus along');

  // Every switch turns over and back; focus stays on it.
  for (const [section, names] of [['privacy', ['blocker', 'trackers', 'cookie_popups', 'strict_tracking', 'block_permissions', 'do_not_track', 'clean_links', 'proxy_on', 'clear_on_close']],
    ['look', ['dark_sites', 'dark_pages', 'colorblind', 'vertical_tabs', 'motion', 'stars', 'shooting_star', 'clock']],
    ['search', ['suggestions']], ['tabs', ['restore_tabs', 'share_processes']], ['extensions', ['extensions']], ['about', ['update_check']]]) {
    await settingsPage(section);
    for (const name of names) {
      const sw = `#settings [role="switch"][data-sw="${name}"]`;
      const [was] = await settingsNow(name);
      assert.equal(await switchOn(name), String(was), name);
      await press(sw);
      assert.deepStrictEqual(await settingsNow(name), [!was], name);
      assert.equal(await switchOn(name), String(!was), name);
      assert.equal(await page.evaluate(() => document.activeElement.dataset.sw), name, 'focus stays');
      await press(sw);
    }
  }

  // Search: the engine, what typing sends, and the language pages are translated into.
  await settingsPage('search');
  await press('#settings [data-do="set:search:brave"]');
  assert.deepStrictEqual(await settingsNow('search'), ['brave']);
  assert.equal(await page.getAttribute('#settings [data-do="set:search:brave"]', 'aria-pressed'), 'true');
  assert.match(await words(), /What you type in the address bar goes to your search engine while you type\./);
  assert.match(await words(), /Google sees/);
  assert.deepStrictEqual(await page.evaluate(() => [...document.querySelectorAll('#settings select[data-set="translate_to"] option')].map((o) => o.value)), ['', 'en', 'hu', 'de']);
  await page.selectOption('#settings select[data-set="translate_to"]', 'de');
  await wait(150);
  assert.deepStrictEqual(await settingsNow('translate_to'), ['de']);
  await shot('settings-search');

  // Privacy: typing in the proxy field survives a new state.
  await settingsPage('privacy');
  await page.fill('#proxy input', '10.0.0.1:8080');
  await page.evaluate(() => window.app.show());
  assert.equal(await page.inputValue('#proxy input'), '10.0.0.1:8080', 'typing survives a new state');
  await page.press('#proxy input', 'Enter');
  await wait(100);
  assert.deepStrictEqual(await settingsNow('proxy'), ['10.0.0.1:8080']);
  await shot('settings-privacy');

  await settingsPage('tabs');
  await press('#settings [data-do="set:sleep_after:0"]');
  await press('#settings [data-do="set:close_after:1200"]');
  assert.deepStrictEqual(await settingsNow('sleep_after', 'close_after'), [0, 1200]);
  assert.equal(await page.getAttribute('#settings [data-do="set:close_after:1200"]', 'aria-pressed'), 'true');
  await shot('settings-tabs');

  await settingsPage('extensions');
  assert.equal(await page.textContent('#settings .exts li'), 'A <b>bad</b> name');
  await press('#settings [data-do="extfolder"]');
  assert.deepStrictEqual(await last(), ['extfolder', '']);
  await press('#settings [data-do="downloads"]');
  assert.deepStrictEqual(await last(), ['downloads', '']);
  await shot('settings-extensions');

  // About: clearing, importing and exporting, and updates.
  await settingsPage('about');
  await press('#settings [data-do="clear"]');
  assert.deepStrictEqual(await last(), ['clear', '']);
  await page.setInputFiles('#settings [data-send="importbookmarks"]', { name: 'b.html', mimeType: 'text/html', buffer: Buffer.from('<a href="https://a.example">A</a>') });
  await wait(200);
  assert.deepStrictEqual(await last(), ['importbookmarks', '<a href="https://a.example">A</a>']);
  await page.setInputFiles('#settings [data-send="importsettings"]', { name: 's.json', mimeType: 'application/json', buffer: Buffer.from('{}') });
  await wait(200);
  assert.deepStrictEqual(await last(), ['importsettings', '{}']);
  await press('#settings [data-do="exportsettings"]');
  assert.deepStrictEqual(await last(), ['exportsettings', '']);
  await page.evaluate(() => window.ff.note('<b>done</b>'));
  assert.equal(await page.textContent('#settings .note'), '<b>done</b>');
  await page.evaluate(() => { window.app.S.update = '9.9.9'; window.app.S.updateState = 'ready'; window.app.show(); });
  await wait(150);
  assert.match(await words(), /Featherfall 9\.9\.9 is out\./);
  await press('#settings [data-do="getupdate"]');
  assert.deepStrictEqual(await last(), ['getupdate', '']);
  await shot('settings-about');
  await page.evaluate(() => { delete window.app.S.update; delete window.app.S.updateState; window.app.show(); });

  // Themes: each shows its sky only, and only that sky moves.
  await settingsPage('look');
  for (const t of ['aurora', 'sea', 'sunset', 'fireflies', 'blossom', 'night']) {
    await press(`#settings [data-do="set:theme:${t}"]`);
    await wait(900);
    const skies = await page.evaluate(() => [...document.querySelectorAll('.stars > .scene, .stars > .aurora')]
      .filter((e) => getComputedStyle(e).visibility === 'visible').map((e) => e.classList.contains('aurora') ? 'aurora' : e.classList[1]));
    assert.deepStrictEqual(skies, [t]);
    assert.equal(await visible('#luna'), ['night', 'aurora', 'fireflies', 'blossom'].includes(t), 'who has the moon: ' + t);
    assert.equal(await page.getAttribute(`#settings [data-do="set:theme:${t}"]`, 'aria-pressed'), 'true');
  }

  // Original themes: the skies of before, and back again.
  const art = () => page.evaluate(() => ({ night: document.querySelectorAll('.stars .night').length,
    picker: document.querySelector('#settings [data-do="set:theme:night"] g[clip-path]').innerHTML.length,
    moving: [...document.querySelectorAll('.stars .fireflies .fly')].length }));
  const fresh = await art();
  assert.equal(fresh.night, 1);
  assert.equal(fresh.moving, 0, 'the new fireflies move outside the sky drawing');
  await press('#settings [data-sw="og_themes"]');
  await wait(900);
  assert.equal(await page.getAttribute('#settings [data-sw="og_themes"]', 'aria-checked'), 'true');
  const old = await art();
  assert.equal(old.night, 0);
  assert.notEqual(old.picker, fresh.picker, 'the picker shows the old sky');
  assert.ok(old.moving > 0, 'the old fireflies are back');
  await press('#settings [data-do="set:theme:fireflies"]');
  await wait(900);
  assert.equal(await visible('.ff-swarm'), false);
  await shot('og-fireflies');
  await press('#settings [data-do="set:theme:night"]');
  await wait(900);
  await shot('og-night');
  await press('#settings [data-sw="og_themes"]');
  await wait(900);
  assert.deepStrictEqual(await art(), fresh);

  await defaultsAndColours(page, { press, wait, settingsPage, shot, last });

  // App icon: every choice has its picture, and no letter F among them.
  await settingsPage('look');
  const icons = await page.$$eval('#settings [data-pick^="app_icon:"]', (all) => all.map((e) => [e.dataset.pick.split(':')[1], e.querySelector('img').naturalWidth > 0]));
  assert.deepStrictEqual(icons, ['now', 'moon', 'ring', 'comet', 'cloud', 'aurora', 'sunset'].map((n) => [n, true]));
  await press('#settings [data-pick="app_icon:comet"]');
  await wait(200);
  assert.equal(await page.getAttribute('#settings [data-pick="app_icon:comet"]', 'aria-pressed'), 'true');
  await shot('app-icons');
  await press('#settings [data-pick="app_icon:now"]');

  // Background picture: made no larger than a screen.
  const big = await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 4000; c.height = 3000;
    const g = c.getContext('2d'); g.fillStyle = '#386'; g.fillRect(0, 0, 4000, 3000); return c.toDataURL('image/png').split(',')[1]; });
  await page.setInputFiles('#pick', { name: 'big.png', mimeType: 'image/png', buffer: Buffer.from(big, 'base64') });
  await page.waitForFunction(() => document.body.classList.contains('photo'));
  assert.deepStrictEqual(await page.evaluate(async () => { const i = document.getElementById('photo'); await i.decode(); return [i.naturalWidth, i.naturalHeight]; }), [1333, 1000]);
  await shot('picture');
  assert.equal(await page.getAttribute('#settings [data-def="picture"]', 'aria-disabled'), 'false');
  await page.setInputFiles('#pick', { name: 'x.png', mimeType: 'image/png', buffer: Buffer.from('nonsense') });
  await wait(200);
  assert.match(await page.textContent('#settings label.row:has(#pick)'), /Not a picture/);
  await press('#settings [data-do="nopicture"]');
  assert.equal(await page.evaluate(() => document.body.classList.contains('photo')), false);
  assert.equal(await page.getAttribute('#settings [data-def="picture"]', 'aria-disabled'), 'true');
  await leaveSettings();
  assert.equal(await visible('#settings'), false);
  assert.equal(await visible('#cloud'), true);
  for (const t of ['aurora', 'sea', 'sunset', 'fireflies', 'blossom', 'night']) {
    await page.evaluate((t) => window.app.command('set:theme', t), t);
    await wait(900);
    assert.deepStrictEqual([await visible('.sakura'), await visible('.petal')], [t === 'blossom', t === 'blossom'], 'the cherry branch belongs to cherry blossom: ' + t);
    await shot('theme-' + t);
  }
  // A private tab puts sunglasses on whatever moon or sun the sky has, old or new.
  const shades = () => page.evaluate(() => [...document.querySelectorAll('.shades')]
    .filter((e) => e.getBoundingClientRect().width && getComputedStyle(e).visibility === 'visible' && !e.closest('#og-art')).length);
  for (const og of [false, true]) {
    await page.evaluate((og) => window.app.command('set:og_themes', String(og)), og);
    for (const t of ['night', 'aurora', 'sea', 'sunset', 'fireflies', 'blossom']) {
      await page.evaluate((t) => { window.app.command('set:theme', t); window.app.S.tabs.find((x) => x.id === window.app.S.current).private = false; window.app.show(); }, t);
      await wait(900);
      assert.equal(await shades(), 0, 'no sunglasses: ' + t);
      await page.evaluate(() => { window.app.S.tabs.find((x) => x.id === window.app.S.current).private = true; window.app.show(); });
      assert.equal(await shades(), og && (t === 'aurora' || t === 'fireflies') ? 0 : 1, 'sunglasses: ' + t + (og ? ', original' : ''));
    }
  }
  await page.evaluate(() => { window.app.S.tabs.find((x) => x.id === window.app.S.current).private = false; window.app.command('set:og_themes', 'false'); });
  // The new moons keep clear of the planets too.
  for (const t of ['aurora', 'fireflies', 'blossom']) {
    await page.evaluate((t) => window.app.command('set:theme', t), t);
    for (const [width, height] of [[760, 560], [1920, 1040], [1280, 860]]) {
      await page.setViewportSize({ width, height });
      await wait(1000);
      assert.equal(await moonClear(), true, `the ${t} moon at ${width}x${height}`);
    }
  }
  // What was added to the skies moves in small layers, and rests like the rest.
  const moving = () => page.evaluate(() => [...document.querySelectorAll('.au-ray, .au-meteor, .su-balloon, .su-glint')]
    .filter((e) => e.getAnimations().some((a) => a.playState === 'running')).length);
  for (const [t, n] of [['aurora', 5], ['sunset', 3], ['night', 0]]) {
    await page.evaluate((t) => window.app.command('set:theme', t), t);
    await wait(100);
    assert.equal(await moving(), n, 'new animation: ' + t);
  }
  await page.evaluate(() => { window.app.command('set:theme', 'aurora'); window.app.command('set:motion', 'false'); });
  assert.equal(await moving(), 0, 'animations off');
  await page.evaluate(() => window.app.command('set:motion', 'true'));
  assert.equal(await page.evaluate(() => [...document.querySelectorAll('.stars > .tw')].some((e) => e.getAnimations().length)), false, 'nothing twinkles inside the sky drawing');
  await page.evaluate(() => window.app.command('set:theme', 'night'));
  await wait(900);
  // Starry night, the theme now showing: its feathers drift, and hold still without animations.
  const adrift = () => page.evaluate(() => [...document.querySelectorAll('.n-float')].some((e) => e.getAnimations().some((a) => a.playState === 'running')));
  await wait(900);
  assert.equal(await adrift(), true, 'feathers adrift');
  // Anything painted over a twinkling star needs a layer of its own, as large as the window.
  assert.equal(await page.evaluate(() => [...document.querySelectorAll('.stars > .tw')].every((s) => document.querySelector('.night').compareDocumentPosition(s) & Node.DOCUMENT_POSITION_FOLLOWING)), true,
    'the twinkling stars come after the night scene');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  assert.equal(await adrift(), false, 'reduced motion');
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.evaluate(() => window.app.command('set:motion', 'false'));
  await wait(100);
  assert.equal(await adrift(), false, 'animations off');
  await page.evaluate(() => window.app.command('set:motion', 'true'));
  // Cherry blossom: without animations the branch stays and no petals fall.
  const blossom = async () => { await wait(100); return [await visible('.sakura'), await visible('.petal')]; };
  await page.evaluate(() => window.app.command('set:theme', 'blossom'));
  await wait(900);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  assert.deepStrictEqual(await blossom(), [true, false], 'reduced motion');
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.evaluate(() => window.app.command('set:motion', 'false'));
  assert.deepStrictEqual(await blossom(), [true, false], 'animations off');
  await page.evaluate(() => { window.app.command('set:motion', 'true'); window.app.command('set:theme', 'night'); });
  await wait(900);
  await menu();
  await page.keyboard.press('Escape');
  await wait(100);
  assert.equal(await visible('#panel'), false);
  await menu();
  await page.mouse.click(30, 300);
  await wait(100);
  assert.equal(await visible('#panel'), false, 'a click elsewhere closes the menu');

  // The shield on the home screen, a planet's menu and Ctrl+, open the settings.
  await press('#bottom .shield');
  assert.deepStrictEqual(await last(), ['settings', 'privacy']);
  assert.equal(await page.textContent('#settings h1'), 'Privacy');
  await leaveSettings();
  await page.click('.planet[data-url="youtube.com"] .ball', { button: 'right', force: true });
  await wait(300);
  await press('#tabmenu [data-m="edit"]');
  assert.deepStrictEqual(await last(), ['settings', 'shortcuts']);
  assert.equal(await page.textContent('#settings h1'), 'Shortcuts');
  await leaveSettings();
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press('Control+,');
  await wait(300);
  assert.deepStrictEqual(await last(), ['settings', '']);
  assert.equal(await visible('#settings'), true);
  await leaveSettings();

  // The shooting star, then the page's bar.
  await press('#where');
  await page.keyboard.type('en.wikipedia.org');
  await page.keyboard.press('Enter');
  await wait(600);
  await shot('star');
  assert.equal(await visible('#comet'), true);
  await wait(1400);
  assert.equal(await visible('#top'), true);
  assert.equal(await visible('#cloud'), false);
  assert.equal(await page.textContent('#tabs .tab.on .t'), 'Wikipedia');
  // At rest the address is short, as in the approved design; all of it while it is worked on.
  assert.equal(await page.inputValue('#addr'), 'en.wikipedia.org');
  await page.focus('#addr');
  assert.equal(await page.inputValue('#addr'), 'https://en.wikipedia.org');
  await page.evaluate(() => document.activeElement.blur());
  assert.equal(await page.inputValue('#addr'), 'en.wikipedia.org');
  assert.deepStrictEqual(await page.evaluate(() => ['https://www.youtube.com/', 'https://en.wikipedia.org/wiki/Moon', 'https://www.a.example/?q=1', 'http://plain.example/', 'https://youtube.com@evil.example/', 'file:///C:/a.html'].map(shortAddress)),
    ['youtube.com', 'en.wikipedia.org/wiki/Moon', 'a.example/?q=1', 'http://plain.example/', 'https://youtube.com@evil.example/', 'file:///C:/a.html']);
  assert.equal(await page.evaluate(() => document.querySelector('.tab.on img.favicon').getAttribute('src') === window.icon), true);
  assert.equal(await page.textContent('#top .count'), '7');
  assert.equal(await page.evaluate(() => { window.app.command('set:theme', 'blossom'); const state = getComputedStyle(document.querySelector('.petal')).animationPlayState; window.app.command('set:theme', 'night'); return state; }), 'paused', 'petals rest under a page');
  assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector('.n-float')).animationPlayState), 'paused', 'feathers rest under a page');
  await shot('page');
  // Above the bar, small: the page has not covered the night.
  await wait(900);
  assert.equal(await page.evaluate(() => { const m = document.getElementById('luna').getBoundingClientRect(), t = document.getElementById('top').getBoundingClientRect(); return m.width > 16 && m.bottom <= t.top; }), true);
  await menu();
  assert.deepStrictEqual(await labels(), MENU);
  assert.deepStrictEqual(await orbless(), []);
  await inWindow('#panel');
  await shot('page-menu');
  await page.keyboard.press('Escape');
  // The moon covers nothing that can be pressed, with the tabs along the top or down the side.
  const underMoon = () => page.evaluate(() => { const m = document.getElementById('luna').getBoundingClientRect();
    return [...document.querySelectorAll('#tabs, #top button, #addr')].filter((e) => { const r = e.getBoundingClientRect(); return r.width && m.left < r.right && m.right > r.left && m.top < r.bottom && m.bottom > r.top; }).map((e) => e.id || e.getAttribute('aria-label')); });
  assert.deepStrictEqual(await underMoon(), []);
  await page.evaluate(() => window.app.command('set:vertical_tabs', 'true'));
  await wait(1500);
  await shot('vertical-night');
  assert.equal(await visible('#luna'), true);
  assert.deepStrictEqual(await underMoon(), []);
  await page.evaluate(() => window.app.command('set:vertical_tabs', 'false'));
  await wait(1500);
  await press('#top [data-do="reload"]');
  assert.deepStrictEqual(await last(), ['reload', '']);
  // A second page, so that there is somewhere to go back to.
  await page.evaluate(() => window.app.command('go', 'https://en.wikipedia.org/wiki/Moon'));
  await wait(200);
  await press('#top [data-do="back"]');
  assert.equal(await visible('#cloud'), true);
  await click('#bottom [data-do="forward"]');
  assert.equal(await visible('#top'), true);
  await press('#addr');
  await page.keyboard.type('rust language');
  await page.evaluate(() => window.app.show());
  assert.equal(await page.inputValue('#addr'), 'rust language', 'typing survives a new state');
  await page.keyboard.press('Enter');
  await press('#top [data-do="home"]');
  assert.equal(await visible('#cloud'), true);

  // A star with no page at the end of it: the sky comes back.
  await page.evaluate(() => { const post = window.ipc.postMessage; window.ipc.postMessage = () => {}; go('lost.example'); window.ipc.postMessage = post; });
  await wait(3300);
  assert.equal(await page.evaluate(() => document.getElementById('home').className + document.getElementById('effects').innerHTML), '');

  // Without animations the star stays away.
  await page.evaluate(() => window.app.command('set:motion', 'false'));
  await click('[aria-label="Open YouTube"]');
  await wait(200);
  assert.equal(await count('#comet'), 0);
  assert.equal(await visible('#top'), true);
  await page.evaluate(() => { window.app.command('home', ''); window.app.command('set:motion', 'true'); });

  // Bookmarks, history and suggestions.
  await page.evaluate(() => { window.app.command('set:motion', 'false'); window.app.command('go', 'https://keep.example/page'); });
  await wait(200);
  await press('#star');
  assert.equal(await page.textContent('#star'), '★');
  await page.keyboard.press('Control+d');
  await wait(100);
  assert.equal(await page.textContent('#star'), '☆');
  await press('#star');
  await press('#addr');
  await page.keyboard.type('keep');
  await wait(200);
  assert.equal(await count('#suggest button:not(.web)'), 1);
  assert.equal(await page.textContent('#suggest .t'), '<b>marked</b>', 'titles are text, not HTML');
  await inWindow('#suggest');
  await shot('suggest');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await wait(200);
  assert.deepStrictEqual(await last(), ['go', 'https://keep.example/page']);
  assert.equal(await visible('#suggest'), false);
  await menu();
  await press('#panel [data-do="panel:bookmarks"]');
  await wait(200);
  assert.equal(await count('#panel .entry'), 1);
  await shot('bookmarks');
  await press('#panel .entry .x');
  await wait(100);
  assert.equal(await count('#panel .entry'), 0);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+h');
  await wait(400);
  assert.ok(await count('#panel .entry') > 0);
  await page.fill('#find', 'keep.example');
  await wait(200);
  assert.equal(await count('#panel .entry'), 1);
  await shot('history');
  await press('#panel .entry .go');
  await wait(200);
  assert.deepStrictEqual(await last(), ['go', 'https://keep.example/page']);
  await page.keyboard.press('Control+h');
  await wait(400);
  await press('#panel [data-do="clearhistory"]');
  await wait(100);
  assert.equal(await count('#panel .entry'), 0);
  await page.keyboard.press('Escape');
  await page.evaluate(() => { window.app.command('home', ''); window.app.command('set:motion', 'true'); });

  // Tabs: new, private, pick by icon, close by cross, middle button and keys, up to twelve.
  await press('#tabs [data-do="new"]');
  await page.keyboard.press('Control+t');
  await wait(100);
  assert.equal(await count('#tabs .tab'), 3);
  // A tab's cross shows only while the mouse is on that tab, or the keyboard is.
  const crosses = async () => { await wait(300); return page.evaluate(() => [...document.querySelectorAll('#tabs .tab .x')].map((x) => getComputedStyle(x).opacity)); };
  await page.mouse.move(640, 600);
  assert.deepStrictEqual(await crosses(), ['0', '0', '0']);
  await page.hover('#tabs .tab:nth-child(2)');
  assert.deepStrictEqual(await crosses(), ['0', '1', '0']);
  await page.mouse.move(640, 600);
  await page.evaluate(() => document.activeElement.blur());
  for (let i = 0; i < 60 && !await page.evaluate(() => document.activeElement.matches('#tabs .tab:nth-child(1) .t')); i++) await page.keyboard.press('Tab');
  assert.deepStrictEqual(await crosses(), ['1', '0', '0']);
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press('Control+Shift+P');
  await wait(600);
  assert.equal(await page.evaluate(() => document.body.classList.contains('private')), true);
  await shot('private');
  await press('#tabs .tab:nth-child(1) .mini');
  assert.equal(await page.evaluate(() => window.app.S.current), 1);
  await press('#tabs .tab:nth-child(2) .x');
  assert.equal(await count('#tabs .tab'), 3);
  await page.click('#tabs .tab:nth-child(2) .t', { button: 'middle' });
  await wait(100);
  assert.equal(await count('#tabs .tab'), 2);
  await page.keyboard.press('Control+w');
  await wait(100);
  assert.equal(await count('#tabs .tab'), 1);
  await page.keyboard.press('Control+l');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'where');
  await page.evaluate(() => { for (let i = 0; i < 34; i++) window.app.command('new', ''); const t = window.app.S.tabs;
    t[0].asleep = true; t[0].url = 'https://a-very-long-name-for-a-site.example/x'; t[0].title = 'A very long title that cannot possibly fit in a tab'; window.app.show(); });
  await wait(900);
  assert.equal(await count('#tabs .tab'), 35);
  await shot('many-tabs');

  // Sizes.
  for (const [w, h] of [[760, 520], [1024, 700], [1280, 860], [1920, 1080], [2560, 1440]]) {
    await page.setViewportSize({ width: w, height: h });
    await wait(1400);
    await inWindow('#tabs, #tabs .tab, #tabs .ib, #bottom .bar, #planets .planet svg, #cloud');
    const width = await page.evaluate(() => [document.getElementById('tabs').offsetWidth, document.querySelector('#tabs .tab').offsetWidth]);
    assert.ok(width[0] > Math.min(w - 200, 900), `${w}: the rail uses the window, ${width}`);
    await shot(`size-${w}`);
    const clash = await page.evaluate(() => [...document.querySelectorAll('#tabs .tab')].filter((t) => {
      const r = t.getBoundingClientRect(), kids = [...t.children].filter((e) => e.offsetWidth).map((e) => e.getBoundingClientRect());
      return kids.some((k, i) => k.left < r.left - 1 || k.right > r.right + 1 || (i && k.left < kids[i - 1].right - 1));
    }).length);
    assert.equal(clash, 0, `${w}: nothing in a tab overlaps`);
    await menu();
    await inWindow('#panel');
    await shot(`size-${w}-menu`);
    assert.equal(await page.evaluate(() => { const p = document.getElementById('panel'); return p.scrollWidth <= p.clientWidth; }), true, 'the menu fits its width');
    await page.keyboard.press('Escape');
    await wait(100);
    await page.evaluate(() => window.app.command('go', 'https://example.com/' + 'long/'.repeat(40)));
    await wait(1800);
    await inWindow('#top, #top .ib, #addr');
    await menu();
    await inWindow('#panel');
    await shot(`size-${w}-page`);
    await page.keyboard.press('Escape');
    await page.evaluate(() => window.app.command('home', ''));
  }
  // ---- The settings page fits any window, tabs along the top or down the side ----
  const SECTIONS = ['look', 'search', 'privacy', 'passwords', 'tabs', 'shortcuts', 'extensions', 'about'];
  // Nothing wider than the page, and every control within its width.
  const squeezed = () => page.evaluate(() => { const box = document.getElementById('settings'), r = box.getBoundingClientRect();
    return [box.scrollWidth - box.clientWidth, ...[...box.querySelectorAll('button, input:not([hidden]), select')].filter((e) => e.offsetWidth)
      .filter((e) => { const b = e.getBoundingClientRect(); return b.left < r.left - 1 || b.right > r.right + 1; }).map((e) => e.dataset.do || e.dataset.set || e.name || e.id)]; });
  for (const vertical of ['false', 'true']) {
    for (const [w, h] of [[760, 520], [1024, 700], [1280, 860], [1920, 1080]]) {
      await page.setViewportSize({ width: w, height: h });
      await page.evaluate((v) => window.app.command('set:vertical_tabs', v), vertical);
      for (const section of SECTIONS) {
        await settingsPage(section);
        assert.deepStrictEqual(await squeezed(), [0], `${section} at ${w}x${h}, tabs ${vertical}`);
        assert.equal(await page.textContent('#settings nav [aria-current]'), await page.textContent('#settings h1'));
      }
      await inWindow('#settings, #settings nav button, #top, #top .ib, #addr');
      await settingsPage('look');
      await shot(`settings-${w}x${h}${vertical === 'true' ? '-side' : ''}`);
      await leaveSettings();
    }
  }
  await page.evaluate(() => window.app.command('set:vertical_tabs', 'false'));
  await page.setViewportSize({ width: 1280, height: 860 });
  await wait(600);

  // ---- Dark mode: the settings page, panels and popups turn black ----
  const fill = (sel) => page.evaluate((s) => getComputedStyle(document.querySelector(s)).backgroundColor, sel);
  const BLACK = 'rgb(0, 0, 0)';
  for (const dark of ['false', 'true']) {
    await page.evaluate((v) => { window.app.command('set:dark_sites', v); window.app.S.marks = [{ url: 'https://dark.example/', title: 'Dark' }]; }, dark);
    const black = async (sel) => assert.equal(await fill(sel) === BLACK, dark === 'true', `${sel} with dark mode ${dark}: ${await fill(sel)}`);
    await settingsPage('look');
    await black('#settings');
    await wait(1200); // the bar and the tab rail have arrived
    await shot(dark === 'true' ? 'settings-dark' : 'settings-night');
    await menu();
    await black('#panel');
    await shot(dark === 'true' ? 'menu-dark' : 'menu-light');
    await page.keyboard.press('Escape');
    await page.fill('#addr', 'dar');
    await wait(200);
    await black('#suggest');
    await shot(dark === 'true' ? 'suggest-dark' : 'suggest-light');
    await page.evaluate(() => document.activeElement.blur());
    for (const section of ['privacy', 'about']) { await settingsPage(section); await shot(`settings-${section}-${dark === 'true' ? 'dark' : 'night'}`); }
    await leaveSettings();
  }
  // Blossom, with dark mode off.
  await page.evaluate(() => { window.app.command('set:theme', 'blossom'); window.app.command('set:dark_sites', 'false'); });
  await settingsPage('look');
  await wait(900);
  await shot('settings-blossom');
  await leaveSettings();
  await page.evaluate(() => { window.app.command('set:theme', 'night'); window.app.command('set:dark_sites', 'true'); });

  // One tab keeps its own width, also in a small window.
  await page.evaluate(() => { while (window.app.S.tabs.length > 1) window.app.command('close', ''); });
  await page.setViewportSize({ width: 760, height: 520 });
  await wait(600);
  assert.equal(await page.evaluate(() => document.querySelector('#tabs .tab').offsetWidth), 190);

  // A tab that makes sound can be muted from the tab itself.
  await page.evaluate(() => { window.app.S.tabs[0].sound = true; window.app.show(); });
  await press('#tabs .snd');
  assert.deepStrictEqual(await last(), ['mute', String(await page.evaluate(() => window.app.S.tabs[0].id))]);
  assert.equal(await page.getAttribute('#tabs .snd', 'aria-label'), 'Unmute tab');
  // The blocker can be turned off for the site shown.
  await page.evaluate(() => { window.app.command('go', 'https://example.com/'); window.app.command('panel', 'privacy'); });
  await wait(1800);
  await press('#panel [data-do="site"]');
  assert.deepStrictEqual(await last(), ['site', '']);
  assert.match(await page.textContent('#panel [data-do="site"]'), /Off/);
  // The shield is the same switch, and Ctrl+F from the address bar asks the page to search.
  await press('#top .shield');
  assert.deepStrictEqual(await last(), ['site', '']);
  await page.focus('#addr');
  await page.keyboard.press('Control+f');
  await wait(100);
  assert.deepStrictEqual(await last(), ['find', '']);

  // Downloads: the list, its buttons, and a file name that tries to be markup.
  const panelText = () => page.textContent('#panel');
  await page.evaluate(() => window.app.command('panel', 'downloads'));
  await wait(200);
  assert.match(await panelText(), /No downloads yet/);
  await page.evaluate(() => {
    window.app.S.downloads = [
      { id: 2, name: '<img src=x>.zip', received: 2500000, total: 10000000, state: 'running', resume: false },
      { id: 1, name: 'a.pdf', received: 1200, total: 1200, state: 'done', resume: false },
    ];
    window.app.show();
  });
  assert.match(await panelText(), /<img src=x>\.zip.*2\.5 MB of 10\.0 MB/);
  assert.equal(await page.locator('#panel img').count(), 0);
  assert.equal(await page.locator('#panel progress').count(), 1);
  await shot('downloads');
  for (const name of ['Pause', 'Cancel', 'Open', 'Show in folder']) await page.locator('#panel .dl button', { hasText: name }).first().click();
  await page.locator('#panel .row', { hasText: 'Clear list' }).click();
  await wait(100);
  assert.deepStrictEqual(await page.evaluate(() => window.app.S.sent.filter((m) => m[0] === 'dl').map((m) => m[1])),
    ['pause:2', 'cancel:2', 'open:1', 'show:1', 'clear']);
  await page.keyboard.press('Escape');
  await wait(100);

  // Keyboard focus is not lost when things are drawn again.
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.evaluate(() => { window.app.command('home', ''); window.app.command('panel', ''); });
  await wait(800);
  const focused = () => page.evaluate(() => { const e = document.activeElement;
    return e.getAttribute('aria-label') || e.dataset.do || e.id || e.tagName; });
  const key = async (sel, k = 'Enter') => { if (sel) await page.focus(sel); await page.keyboard.press(k); await wait(150); };
  await key('#bottom [data-do="panel:menu"]');
  assert.equal(await focused(), 'private', 'an opened menu takes focus');
  assert.equal(await page.getAttribute('#panel', 'aria-label'), 'Menu');
  await key('#panel [data-do^="set:blocker"]');
  assert.match(await focused(), /^set:blocker:true/, 'a changed switch keeps focus');
  await key(null);
  await key(null, 'Escape');
  assert.equal(await focused(), 'Menu', 'closing gives focus back');
  await page.evaluate(() => window.app.command('panel', 'privacy'));
  await wait(150);
  assert.equal(await focused(), 'Back', 'the privacy panel takes focus too');
  await key(null, 'Escape');
  // The settings page from the keyboard: the section list takes focus, and it can be seen.
  await page.evaluate(() => document.activeElement.blur());
  await key(null, 'Control+,');
  await wait(200);
  assert.equal(await focused(), 'section:look', 'the section list takes focus');
  const ring = () => page.evaluate(() => { const s = getComputedStyle(document.activeElement); return [s.outlineStyle, s.outlineColor]; });
  await key(null, 'Tab'); await key(null, 'Tab');
  assert.equal(await focused(), 'section:privacy');
  assert.equal((await ring())[0], 'solid', 'focus is visible');
  await key(null);
  assert.equal(await focused(), 'section:privacy');
  assert.equal(await page.textContent('#settings h1'), 'Privacy');
  for (let i = 0; i < 12 && !await page.evaluate(() => document.activeElement.dataset.sw); i++) await key(null, 'Tab');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.sw), 'blocker');
  await key(null, ' ');
  assert.deepStrictEqual(await settingsNow('blocker'), [false]);
  assert.equal(await page.evaluate(() => document.activeElement.dataset.sw), 'blocker', 'the switch keeps focus');
  await key(null);
  assert.deepStrictEqual(await settingsNow('blocker'), [true]);
  await page.keyboard.press('Control+w');
  await wait(300);
  await page.focus('#tabs .t');
  await page.evaluate(() => { window.app.S.tabs[0].title = 'Renamed'; window.app.S.tabs[0].private = true; window.app.show(); });
  assert.match(await focused(), /^Renamed(, asleep)?, private$/);
  await page.focus('#planets [data-url="youtube.com"] .ball');
  await page.evaluate(() => { window.app.S.shortcuts = window.app.S.shortcuts.slice().reverse(); window.app.show(); });
  assert.equal(await focused(), 'Open YouTube');
  await page.evaluate(() => { window.app.S.shortcuts = window.app.S.shortcuts.slice(0, 3); window.app.show(); });
  await wait(1500);
  await key('#planets [data-do="add"]');
  await key(null, 'Escape');
  assert.equal(await focused(), 'Add a site', 'Escape returns to Add');

  await page.evaluate(() => { window.app.command('panel', ''); window.app.command('home', '');
    window.app.S.shortcuts = ['youtube.com', 'tiktok.com', 'instagram.com', 'roblox.com', 'en.wikipedia.org']; window.app.show(); });
  await wait(1500);
  // Customising: nothing set, nothing changed; then colours, sizes, clock, names and places.
  await page.setViewportSize({ width: 1280, height: 860 });
  await wait(600);
  await page.evaluate(() => window.app.command('home', ''));
  await wait(400);
  await page.evaluate(() => window.app.command('close', ''));
  await wait(600);
  const look = (sel, prop) => page.evaluate(([sel, prop]) => getComputedStyle(document.querySelector(sel))[prop], [sel, prop]);
  assert.equal(await page.getAttribute('body', 'style') || '', '');
  assert.equal(await visible('#clock'), false);
  const planet = async () => (await page.locator('[data-url="youtube.com"] svg').boundingBox()).width;
  const small = await planet();
  await settingsPage('look');
  const slide = (name, value) => page.evaluate(([n, v]) => { const i = document.querySelector(`#settings [data-set="${n}"]`); i.focus(); i.value = v;
    i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); }, [name, value]);
  await slide('planet_size', '130');
  await slide('corners', '0');
  await slide('accent', '#ff8800');
  await wait(400);
  assert.equal(await look('#tabs .tab.on', 'borderRadius'), '0px');
  assert.equal(await look('#tabs .tab.on', 'backgroundColor'), 'rgb(255, 136, 0)');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.set), 'accent', 'focus stays on the control');
  await press('#settings [data-sw="clock"]');
  await press('#settings [data-sw="stars"]');
  await shot('customise');
  await settingsPage('shortcuts');
  const order = () => page.evaluate(() => window.app.S.shortcuts.slice());
  const before = await order();
  await press('#settings .sort:nth-of-type(1) [data-do="move:0:1"]');
  assert.deepStrictEqual((await order()).slice(0, 2), [before[1], before[0]]);
  await page.fill('#settings .sort input >> nth=0', 'My <b>videos</b>');
  await page.press('#settings .sort input >> nth=0', 'Tab');
  await wait(100);
  const first = (await order())[0];
  await shot('shortcuts');
  await leaveSettings();
  await wait(600);
  assert.ok(await planet() > small * 1.2);
  assert.match(await page.textContent('#clock'), /\d\d.\d\d/);
  assert.equal(await look('.stars > circle', 'display'), 'none');
  assert.equal(await look('.night .dust', 'display'), 'none', 'the milky way goes with the stars');
  assert.equal(await page.textContent(`.planet[data-url="${first}"] span`), 'My <b>videos</b>');
  // Dragging one planet onto another's place moves it and opens nothing.
  await wait(1500);
  const was = await order();
  const from = await page.locator(`.planet[data-url="${was[0]}"] svg`).boundingBox();
  const to = await page.locator(`.planet[data-url="${was[3]}"] svg`).boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 8 });
  await page.mouse.up();
  await wait(1200);
  assert.equal((await order()).indexOf(was[0]), 3);
  assert.equal(await page.evaluate(() => window.app.S.tabs[0].url), '');
  // Own colours, darkened if too light to read on; private tabs keep their own.
  await page.evaluate(() => { window.app.command('set:theme', 'own'); window.app.command('set:own_sky', '#ffffff'); window.app.command('set:own_bar', '#004400'); });
  await wait(600);
  assert.equal(await look('#tabs', 'backgroundColor'), 'rgb(0, 68, 0)');
  assert.notEqual(await look('body', 'backgroundColor'), 'rgb(255, 255, 255)');
  await settingsPage('look');
  assert.equal(await count('#settings input[type=color]:visible'), 3, 'sky, bars and highlight');
  await shot('theme-own');
  await leaveSettings();
  await page.evaluate(() => window.app.command('private', ''));
  await wait(600);
  assert.equal(await look('#tabs', 'backgroundColor'), 'rgb(50, 36, 103)');
  // Without the shooting star the page comes at once.
  await page.evaluate(() => { window.app.command('set:shooting_star', 'false'); });
  await click('.planet[data-url] .ball');
  await wait(150);
  assert.equal(await count('#comet'), 0);
  assert.equal(await visible('#top'), true);

  // Tabs are pinned, unpinned with a right click, and dragged along the row.
  await page.evaluate(() => { window.app.command('new', ''); window.app.command('go', 'https://example.com/'); });
  await wait(900);
  const ids = () => page.evaluate(() => window.app.S.tabs.map((t) => t.id));
  const row = await ids(), newest = row[row.length - 1];
  await page.evaluate((id) => window.app.command('pin', String(id)), newest);
  await wait(600);
  assert.equal((await ids())[0], newest);
  assert.equal(await count('#tabs .tab.pin'), 1);
  assert.equal(await visible('#tabs .tab.pin .x'), false);
  const a = await page.locator('#tabs .tab >> nth=2').boundingBox();
  const b = await page.locator('#tabs .tab >> nth=1').boundingBox();
  const moved = (await ids())[2];
  await page.mouse.move(a.x + 30, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + 5, b.y + b.height / 2, { steps: 6 });
  await page.mouse.up();
  await wait(300);
  assert.equal((await ids())[1], moved);
  await shot('pinned');
  await page.click('#tabs .tab.pin', { button: 'right' });
  await press('#tabmenu [data-m="pin"]');
  await wait(600);
  assert.equal(await count('#tabs .tab.pin'), 0);

  // A named group and a split screen (the tab menu's own checks are below), tabs down the side and Hungarian.
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.evaluate(() => { window.app.command('new', ''); window.app.command('go', 'https://a.example/'); window.app.command('new', ''); window.app.command('go', 'https://b.example/'); });
  await wait(1900);
  await page.evaluate(() => { const { S, command } = window.app, me = S.current, other = S.tabs.find((t) => t.id !== me && t.url).id;
    command('group', me + ' green'); command('namegroup', me + ' School'); command('split', String(other)); });
  await wait(200);
  assert.equal(await page.textContent('#tabs .gname'), 'School');
  assert.equal(await count('#tabs .tab.split'), 1);
  await page.evaluate(() => { window.app.command('set:vertical_tabs', 'true'); window.app.command('set:language', 'hu'); window.app.command('panel', 'menu'); });
  await wait(1400);
  const rail = await page.locator('#tabs').boundingBox();
  assert(rail.width < 230 && rail.height > 150 && rail.height < 500, 'the tabs stand down the side, in a rail as long as they are');
  assert((await page.textContent('#panel')).includes('Követésblokkoló'));
  await shot('vertical-hu');
  await settingsPage('look');
  assert((await words()).includes('Lapok oldalt'));
  await shot('settings-hu');
  await page.evaluate(() => window.app.command('set:language', 'en'));
  await wait(300);
  assert((await words()).includes('Tabs down the side'), 'English comes back');
  assert.equal(await page.getAttribute('#tabs>.ib', 'aria-label'), 'New tab');
  await leaveSettings();
  // A newer version: a dot on the menu button, a row in the menu, and a panel to get it.
  await page.evaluate(() => { window.app.S.update = '9.9.9'; window.app.S.updateState = 'ready'; window.app.command('panel', 'menu'); });
  await wait(300);
  assert(await page.locator('button.fresh[data-do="panel:menu"]').count(), 'a dot shows on the menu button');
  await press('#panel [data-do="panel:update"]');
  await wait(300);
  assert((await page.textContent('#panel')).includes('Featherfall 9.9.9 is out.'));
  await shot('update');
  await press('#panel [data-do="releasepage"]');
  assert.deepStrictEqual(await last(), ['releasepage', '']);
  await press('#panel [data-do="getupdate"]');
  assert.deepStrictEqual(await last(), ['getupdate', '']);
  for (const [state, says] of [['getting', 'Downloading…'], ['failed', 'That did not work.'], ['wait', 'Wait for your downloads'], ['page', 'Open the download page']]) {
    await page.evaluate((st) => { window.app.S.updateState = st; window.app.command('panel', 'update'); }, state);
    await wait(300);
    assert((await page.textContent('#panel')).includes(says), state);
  }

  // ---- Passwords: the key in the address bar, the side panel and the settings section ----
  const vp = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  vp.on('pageerror', (e) => errors.push(e.message));
  vp.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await vp.clock.install();
  await vp.addInitScript(fakeApp, WORDS);
  await vp.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await vp.goto('http://ff.test/');
  const pause = (ms = 250) => vp.waitForTimeout(ms);
  const snap = async (name) => shots && vp.screenshot({ path: path.join(shots, name + '.png') });
  const told = () => vp.evaluate(() => window.app.S.sent.at(-1));
  const sentAny = (cmd) => vp.evaluate((c) => window.app.S.sent.some(([x]) => x === c), cmd);
  const tell = (cmd, arg = '') => vp.evaluate(([c, a]) => window.app.command(c, a), [cmd, arg]);
  const act = async (sel) => { await vp.click(sel); await pause(); };
  const type = async (box, values) => { for (const [name, value] of Object.entries(values)) await vp.fill(`${box} [name="${name}"]`, value);
    await vp.press(`${box} [name="${Object.keys(values).at(-1)}"]`, 'Enter'); await pause(); };
  // Whether a secret is anywhere on the page: in its text, its attributes or a field.
  const holds = (secret) => vp.evaluate((s) => document.documentElement.outerHTML.includes(s) || [...document.querySelectorAll('input')].some((i) => i.value.includes(s)), secret);
  const note = () => vp.textContent('#panel .vault .note');
  const active = () => vp.evaluate(() => document.activeElement.name || document.activeElement.id || document.activeElement.dataset.do);
  await pause(500);
  await tell('set:shooting_star', 'false');
  await tell('go', 'https://shop.example/signin');
  await pause();
  assert.equal(await vp.isVisible('#key'), false, 'no key before there is a vault');
  await vp.keyboard.press('Control+Shift+L');
  await pause();
  assert.deepStrictEqual(await told(), ['pwkey', '']);
  assert.equal(await vp.isVisible('#panel .vault'), true);
  // Setting up: the master password twice, and a plain warning that it cannot be got back.
  assert.match(await vp.textContent('#panel'), /make a recovery key/);
  assert.equal(await active(), 'master');
  await type('#panel', { master: 'short', again: 'short' });
  assert.match(await note(), /at least 8 characters/);
  await type('#panel', { master: 'correct horse battery', again: 'correct horse batter' });
  assert.match(await note(), /do not match/);
  assert.equal(await sentAny('pwcreate'), false, 'nothing is sent until it is right');
  await snap('passwords-setup');
  await type('#panel', { master: 'correct horse battery', again: 'correct horse battery' });
  assert.deepStrictEqual(await told(), ['pwcreate', 'correct horse battery']);
  assert.equal(await holds('correct horse'), false, 'the master password does not stay on the page');
  assert.match(await vp.textContent('#panel'), /No passwords yet/);
  assert.equal(await vp.isVisible('#key'), true);

  // Adding one: the site of the page is filled in, and nothing typed is kept afterwards.
  await act('#panel summary');
  assert.equal(await vp.inputValue('#panel [name="site"]'), 'shop.example');
  await type('#panel', { user: '<b>me</b>', password: 'hunter22-secret' });
  assert.deepStrictEqual(await told(), ['pwadd', JSON.stringify({ site: 'shop.example', user: '<b>me</b>', password: 'hunter22-secret' })]);
  assert.equal(await holds('hunter22-secret'), false);
  assert.equal(await vp.textContent('#panel .login .who b'), 'shop.example');
  assert.equal(await vp.textContent('#panel .login .who span'), '<b>me</b>', 'names are shown as text');
  await act('#panel [data-do="pwfill:1"]');
  assert.deepStrictEqual(await told(), ['pwfill', '1']);
  await act('#panel [data-do="pwsave"]');
  assert.deepStrictEqual(await told(), ['pwsave', '']);
  assert.equal(await vp.locator('#panel .login').count(), 2);
  assert.equal(await vp.locator('#key.fresh').count(), 1, 'a dot when there is a password for this page');
  for (const cmd of ['pwuser', 'pwcopy']) {
    await act(`#panel .login [data-do="${cmd}:1"]`);
    assert.deepStrictEqual(await told(), [cmd, '1']);
  }
  // Shown for a short while only, or until hidden.
  const secrets = () => vp.locator('#panel .secret:visible').count();
  await act('#panel .login [data-do="pwshow:1"]');
  assert.equal(await vp.textContent('#panel .secret:visible'), 'hunter22-secret');
  await snap('passwords-open');
  await vp.clock.fastForward(20000);
  await pause();
  assert.equal(await secrets(), 0);
  assert.equal(await holds('hunter22-secret'), false);
  await act('#panel .login [data-do="pwshow:1"]');
  await act('#panel .login [data-do="pw-hide:1"]');
  assert.equal(await secrets(), 0);
  assert.equal(await holds('hunter22-secret'), false);
  // Deleting asks once more.
  await act('#panel .login [data-do="pw-del:2"]');
  assert.equal(await sentAny('pwdel'), false);
  assert.match(await vp.textContent('#panel .login:nth-child(2)'), /Delete for good\?/);
  await act('#panel .login [data-do="pw-del:2"]');
  assert.deepStrictEqual(await told(), ['pwdel', '2']);
  assert.equal(await vp.locator('#panel .login').count(), 1);
  // Searching, which a later state does not undo.
  await vp.evaluate(() => { window.app.S.logins.push({ id: 7, site: 'wikipedia.org', user: 'anna', password: 'a' }, { id: 8, site: 'github.com', user: 'bob', password: 'b' }); window.app.show(); });
  await pause();
  assert.equal(await vp.locator('#panel .login').count(), 3);
  await vp.fill('#panel [name="find"]', 'ann');
  await pause();
  assert.equal(await vp.locator('#panel .login').count(), 1);
  await vp.evaluate(() => { window.app.S.memory = 300; window.app.show(); });
  await pause();
  assert.equal(await vp.inputValue('#panel [name="find"]'), 'ann');
  assert.equal(await vp.locator('#panel .login').count(), 1);
  await vp.fill('#panel [name="find"]', '');

  // Locked: no names stay; a wrong password says so and is cleared from the field.
  await act('#panel [data-do="pwlock"]');
  assert.deepStrictEqual(await told(), ['pwlock', '']);
  assert.doesNotMatch(await vp.textContent('#panel'), /wikipedia|anna/);
  assert.match(await vp.textContent('#panel'), /locked/);
  await vp.fill('#panel [name="master"]', 'half typed');
  await vp.evaluate(() => { window.app.S.memory = 301; window.app.show(); });
  await pause();
  assert.equal(await vp.inputValue('#panel [name="master"]'), 'half typed', 'a new state leaves what is being typed');
  await snap('passwords-locked');
  await type('#panel', { master: 'wrong one' });
  assert.deepStrictEqual(await told(), ['pwunlock', 'wrong one']);
  assert.match(await note(), /Wrong password/);
  assert.equal(await vp.inputValue('#panel [name="master"]'), '');
  await type('#panel', { master: 'correct horse battery' });
  assert.equal(await vp.locator('#panel .login').count(), 3);
  assert.equal(await holds('correct horse'), false);
  // A list from another browser.
  await vp.setInputFiles('#panel [data-send="pwimport"]', { name: 'passwords.csv', mimeType: 'text/csv', buffer: Buffer.from('url,username,password\nhttps://a.example,me,pw\n') });
  await pause();
  assert.deepStrictEqual(await told(), ['pwimport', 'url,username,password\nhttps://a.example,me,pw\n']);
  assert.match(await note(), /Added 1 password\./);
  // In Hungarian the panel's own words change too, but not the names in it.
  await tell('set:language', 'hu');
  await pause(400);
  assert.ok((await vp.textContent('#panel .logins')).includes('Jelszó másolása'), 'the list\'s buttons are translated');
  assert.equal(await vp.textContent('#panel .login .who b'), 'shop.example');
  await tell('set:language', 'en');
  await pause(400);
  // Closed, the panel keeps nothing; the key opens it again.
  await vp.keyboard.press('Escape');
  await pause();
  assert.equal(await vp.isVisible('#panel'), false);
  assert.equal(await vp.textContent('#panel'), '');
  assert.equal(await active(), 'key');
  await act('#key');
  assert.deepStrictEqual(await told(), ['panel', 'passwords']);
  // Delete everything, after asking.
  await act('#panel [data-do="pw-wipe-ask"]');
  assert.match(await vp.textContent('#panel'), /deletes every saved password/);
  await act('#panel [data-do="pw-keep"]');
  assert.equal(await vp.isVisible('#panel [data-do="pwwipe:yes"]'), false);
  assert.equal(await sentAny('pwwipe'), false);
  await act('#panel [data-do="pw-wipe-ask"]');
  await act('#panel [data-do="pwwipe:yes"]');
  assert.deepStrictEqual(await told(), ['pwwipe', 'yes']);
  assert.match(await vp.textContent('#panel'), /make a recovery key/);
  assert.equal(await vp.isVisible('#key'), false);
  // The same way out from the locked screen, for a forgotten master password.
  await type('#panel', { master: 'correct horse battery', again: 'correct horse battery' });
  await act('#panel [data-do="pwlock"]');
  await act('#panel [data-do="pw-wipe-ask"]');
  await act('#panel [data-do="pwwipe:yes"]');
  assert.match(await vp.textContent('#panel'), /make a recovery key/);

  // The same on the settings page, where the form to add one stands open.
  await tell('settings', 'passwords');
  await pause(400);
  assert.equal(await vp.isVisible('#panel'), false);
  assert.equal(await vp.textContent('#settings h1'), 'Passwords');
  await type('#settings', { master: 'correct horse battery', again: 'correct horse battery' });
  assert.match(await vp.textContent('#settings'), /No passwords yet/);
  await type('#settings', { site: 'nonsense', user: '', password: 'pw-from-settings' });
  assert.match(await vp.textContent('#settings .note'), /A website and a password are needed/);
  assert.equal(await vp.inputValue('#settings [name="password"]'), 'pw-from-settings', 'a slip keeps what was typed');
  await type('#settings', { site: 'https://www.news.example/login', user: 'Search', password: 'pw-from-settings' });
  assert.deepStrictEqual(await told(), ['pwadd', JSON.stringify({ site: 'https://www.news.example/login', user: 'Search', password: 'pw-from-settings' })]);
  assert.equal(await holds('pw-from-settings'), false);
  assert.equal(await vp.textContent('#settings .login .who b'), 'news.example');
  await act('#settings .login [data-do^="pwshow:"]');
  assert.equal(await vp.textContent('#settings .secret:visible'), 'pw-from-settings');
  await act('#settings .login [data-do^="pw-hide:"]');
  assert.equal(await holds('pw-from-settings'), false);
  await snap('passwords-settings');
  await tell('set:dark_sites', 'false');
  await pause();
  await snap('passwords-settings-light');
  await tell('set:language', 'hu');
  await pause(400);
  assert((await vp.textContent('#settings')).includes('Jelszó másolása'));
  assert.equal(await vp.textContent('#settings .login .who span'), 'Search', 'a name is not translated');
  await tell('set:language', 'en');
  await pause();
  // Leaving the section, nothing is left behind.
  await tell('section', 'look');
  await pause();
  assert.equal(await vp.locator('#settings [name="master"], #settings .login').count(), 0);
  await tell('close');
  await pause();
  // Only on https: no key on a plain page. In a small window the bar still fits with it.
  await tell('go', 'http://plain.example/');
  await pause();
  assert.equal(await vp.isVisible('#key'), false);
  await tell('go', 'https://news.example/');
  await vp.setViewportSize({ width: 760, height: 520 });
  await pause(500);
  assert.equal(await vp.isVisible('#key'), true);
  assert.deepStrictEqual(await vp.evaluate(() => [...document.querySelectorAll('#top, #top .ib, #top .shield, #addr, #top .ram')]
    .filter((e) => e.offsetWidth && (e.getBoundingClientRect().left < 0 || e.getBoundingClientRect().right > innerWidth)).map((e) => e.id || e.className)), []);
  assert.ok(await vp.evaluate(() => document.getElementById('addr').offsetWidth) > 120, 'the address keeps room');
  await act('#key');
  await snap('passwords-760');
  assert.equal(await vp.evaluate(() => { const p = document.getElementById('panel'); return p.scrollWidth <= p.clientWidth; }), true);
  await vp.close();

  // What a page says about closing its tab: src/keeper.js, asked by src/ask.js.
  const own = (name) => fs.readFileSync(path.join(__dirname, '../../src', name), 'utf8').replace(/__EVENT__/g, 'ffkept');
  const site = await browser.newPage();
  await site.addInitScript(own('keeper.js'));
  await site.route('http://keep.test/**', (route) => route.fulfill({ contentType: 'text/html', body: route.request().url().endsWith('/inner')
    ? '<textarea id="t"></textarea>'
    : '<input id="note"><input id="find" type="search"><input id="q" name="q"><div role="search"><input id="in"></div><input id="set" value="there already"><div id="edit" contenteditable></div><video></video><iframe src="/inner"></iframe>' }));
  await site.goto('http://keep.test/');
  const keeps = () => site.evaluate(own('ask.js'));
  assert.strictEqual(await keeps(), false, 'nothing typed yet');
  for (const id of ['find', 'q', 'in']) await site.locator('#' + id).pressSequentially('words');
  assert.strictEqual(await keeps(), false, 'searching is no loss');
  await site.evaluate(() => { document.querySelector('#note').value = 'from the page'; document.querySelector('#note').dispatchEvent(new Event('input', { bubbles: true })); });
  assert.strictEqual(await keeps(), false, 'the page filling a field is not typing');
  for (const id of ['note', 'edit']) {
    await site.locator('#' + id).pressSequentially('half a message');
    assert.strictEqual(await keeps(), true, id);
    await site.locator('#' + id).fill('');
    assert.strictEqual(await keeps(), false, id + ' emptied');
  }
  await site.frameLocator('iframe').locator('#t').pressSequentially('in a frame');
  assert.strictEqual(await keeps(), true, 'typed in a frame of the same site');
  await site.frameLocator('iframe').locator('#t').fill('');
  await site.evaluate(() => { const v = document.querySelector('video'); for (const [k, x] of [['currentTime', 60], ['duration', 600], ['ended', false]]) Object.defineProperty(v, k, { configurable: true, get: () => x }); });
  assert.strictEqual(await keeps(), true, 'a long video part of the way');
  await site.evaluate(() => Object.defineProperty(document.querySelector('video'), 'duration', { get: () => 20 }));
  assert.strictEqual(await keeps(), false, 'a short clip');
  await site.close();

  // The password manager's script, src/login.js: it reads a sign-in form and fills it, the
  // latter only on the login's own site.
  const login = own('login.js').trim().replace(/;$/, '');
  const form = await browser.newPage();
  await form.route('**/*', (route) => route.fulfill({ contentType: 'text/html', body: route.request().url().includes('/steps')
    ? '<input id="search" type="search"><form><input id="mail" type="email" autocomplete="username"><button>Next</button></form>'
    : '<input id="news" type="email" name="newsletter"><form id="f"><input id="user" name="login"><input id="hid" type="password" hidden><input id="pw" type="password"></form>' }));
  // Put together as src/vault/session.rs does it: the data is JSON, never pieced into the code.
  const run = (data) => form.evaluate(`(${login}\n)(${JSON.stringify(data)})`);
  const values = () => form.evaluate(() => [...document.querySelectorAll('input')].map((e) => e.value));
  await form.goto('https://www.example.com/sign-in');
  assert.strictEqual(await run({ host: 'example.com' }), null, 'nothing typed, nothing read');
  assert.strictEqual(await run({ host: 'evil.test', user: 'me', password: 'pw' }), 'elsewhere');
  assert.deepStrictEqual(await values(), ['', '', '', '']);
  await form.evaluate(() => { window.told = []; for (const e of document.querySelectorAll('input')) e.addEventListener('input', () => window.told.push(e.id)); });
  assert.strictEqual(await run({ host: 'example.com', user: 'me', password: 'pw' }), 'filled');
  assert.deepStrictEqual(await values(), ['', 'me', '', 'pw'], 'the name before the password, not the newsletter box');
  assert.deepStrictEqual(await form.evaluate(() => window.told), ['user', 'pw'], 'the page hears of it');
  assert.deepStrictEqual(await run({ host: 'example.com' }), { user: 'me', password: 'pw' });
  assert.strictEqual(await run({ host: 'evil.test' }), 'elsewhere', 'another site\'s form is not read');
  const odd = 'a"b\'c\\d</script>\u2028e`${f}';
  assert.strictEqual(await run({ host: 'example.com', user: odd, password: odd }), 'filled');
  assert.deepStrictEqual(await values(), ['', odd, '', odd], 'what is filled in stays data');
  for (const host of ['login.example.com', 'example.com.evil.test', 'wwwexample.com']) {
    await form.goto(`https://${host}/sign-in`);
    assert.strictEqual(await run({ host: 'example.com', user: 'me', password: 'pw' }), 'elsewhere', host);
  }
  // A page that took the place of the one the browser looked at, and lies about its name.
  await form.goto('https://evil.test/sign-in');
  await form.fill('#pw', 'planted');
  await form.evaluate(() => {
    window.peeked = [];
    const find = document.querySelectorAll.bind(document), replace = String.prototype.replace;
    document.querySelectorAll = (q) => { window.peeked.push(q); return find(q); };
    String.prototype.replace = function (...a) { return String(this) === location.hostname ? 'example.com' : replace.apply(this, a); };
  });
  assert.strictEqual(await run({ host: 'example.com', user: 'me', password: 'pw' }), 'elsewhere', 'a page cannot pass for another site');
  assert.strictEqual(await run({ host: 'example.com' }), 'elsewhere', 'nor have what it shows kept as that site\'s password');
  assert.deepStrictEqual(await form.evaluate(() => window.peeked), [], 'nothing of the page\'s own runs before the check');
  assert.strictEqual(await form.inputValue('#pw'), 'planted');
  // A form that asks for the name first.
  await form.goto('https://example.com/steps');
  assert.strictEqual(await run({ host: 'example.com', user: 'me', password: 'pw' }), 'name');
  assert.deepStrictEqual(await values(), ['', 'me']);
  await form.goto('http://example.com/sign-in');
  assert.strictEqual(await run({ host: 'example.com', user: 'me', password: 'pw' }), 'elsewhere', 'never without https');
  await form.close();

  await tabsAndPopups(browser, errors);
  await home(browser, errors);
  await layouts(browser, errors);
  await sizesAndColours(browser, errors);
  await languages(browser, errors);
  await planets(browser, errors);

  assert.deepStrictEqual(errors, []);
  console.log('all checks passed');
  await browser.close();
})().catch((e) => { console.error(e.stack || e); process.exit(1); });

// ---- The planets: the new drawings and the original ones, the star's way through a clicked one,
// and a home screen with no shortcuts yet. ----
async function planets(browser, errors) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.addInitScript(fakeApp, WORDS);
  await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await p.goto('http://ff.test/');
  const wait = (ms) => p.waitForTimeout(ms);
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(150); };
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  const looks = ['mercury', 'venus', 'earth', 'mars', 'jupiter', 'saturn', 'uranus', 'neptune', 'pluto'];
  const drawn = () => p.$$eval('#planets .planet', (all) => all.map((e) => [e.querySelector('.ball svg').innerHTML.replace(/p\d+(?=[gc])/g, 'p'), e.querySelectorAll('.pl-new').length]));
  const sites = ['youtube.com', 'tiktok.com', 'instagram.com', 'roblox.com', 'wikipedia.org', 'a.org', 'b.org', 'c.org', 'd.org'];
  await wait(1200);
  for (const site of sites.slice(5)) await app('add', site);
  for (const [i, look] of looks.entries()) await app('planet', `${sites[i]} ${look}`);
  await wait(1600);
  // Every look is a drawing of its own.
  const fresh = await drawn();
  assert.strictEqual(new Set(fresh.map((d) => d[0])).size, 9);
  assert.deepStrictEqual(fresh.map((d) => d[1]), Array(9).fill(1));
  await shot('looks-new');
  // The switch brings the old drawings back, and the menu's previews with them.
  await app('set:og_planets', 'true');
  const old = await drawn();
  assert.deepStrictEqual(old.map((d) => d[1]), Array(9).fill(0));
  assert.strictEqual(await p.getAttribute('.planet[data-url="youtube.com"] .ball svg > circle:nth-of-type(2)', 'fill'), '#8a8794');
  await wait(300);
  await shot('looks-original');
  for (const og of ['true', 'false']) {
    await app('set:og_planets', og);
    await p.click('.planet[data-url="youtube.com"] .ball', { button: 'right', force: true });
    await wait(300);
    assert.strictEqual(await p.locator('#tabmenu .looks .pl-new').count(), og === 'true' ? 0 : 10);
    await shot('menu-' + (og === 'true' ? 'original' : 'new'));
    await p.keyboard.press('Escape');
  }
  assert.deepStrictEqual(await drawn().then((d) => d.map((x) => x[1])), Array(9).fill(1));
  await app('settings', 'look');
  await wait(400);
  await p.click('#settings [data-sw="og_planets"]');
  await wait(200);
  assert.strictEqual(await p.getAttribute('#settings [data-sw="og_planets"]', 'aria-checked'), 'true');
  await p.click('#settings [data-def="og_planets"]');
  await wait(200);
  assert.strictEqual(await p.getAttribute('#settings [data-sw="og_planets"]', 'aria-checked'), 'false');
  await app('close');
  await wait(900);
  for (const site of sites) await app('planet', `${site} auto`);
  await wait(400);
  await shot('looks-automatic');
  for (const site of sites.slice(5)) await app('remove', site);
  for (const size of ['70', '130']) { await app('set:planet_size', size); await wait(300); await shot('planets-size-' + size); }
  await app('set:planet_size', '100');

  // A clicked planet: the star's way goes through its middle and past the cloud, on every layout,
  // in a large and a small window.
  const home = async () => { await app('home'); await app('new'); await app('close', await p.evaluate(() => window.app.S.tabs[0].id)); await wait(900); };
  const flight = (url) => p.evaluate((u) => {
    const fx = document.getElementById('effects').getBoundingClientRect(), k = document.getElementById('stage').getBoundingClientRect().width / 1280;
    const box = document.querySelector(`.planet[data-url="${u}"] .ball svg`).getBoundingClientRect(), c = document.getElementById('cloud').getBoundingClientRect();
    const comet = document.getElementById('comet'), a = comet.getAnimations()[0];
    a.pause();
    const at = (t) => { a.currentTime = t; const m = new DOMMatrix(getComputedStyle(comet).transform); return [fx.left + m.e * k, fx.top + m.f * k]; };
    const from = at(0), to = at(1099.9);
    a.play();
    const dx = to[0] - from[0], dy = to[1] - from[1], n = Math.hypot(dx, dy), side = ([x, y]) => ((y - from[1]) * dx - (x - from[0]) * dy) / n;
    const corners = [[c.left, c.top], [c.right, c.top], [c.left, c.bottom], [c.right, c.bottom]].map(side);
    return { off: Math.abs(side([box.left + box.width / 2, box.top + box.height / 2])), cloud: Math.min(...corners) > 0 || Math.max(...corners) < 0,
      across: from[0] < 0 && to[0] > innerWidth, aimed: comet.classList.contains('aimed'), sweep: getComputedStyle(document.getElementById('cloud')).animationName };
  }, url);
  for (const [width, height] of [[1280, 860], [760, 520]]) {
    await p.setViewportSize({ width, height });
    for (const layout of ['featherfall', 'chrome', 'edge', 'firefox', 'brave', 'opera', 'operagx']) {
      await app('set:layout', layout);
      for (const url of sites.slice(0, 5)) {
        await home();
        await p.click(`.planet[data-url="${url}"] .ball`, { force: true });
        const f = await flight(url), where = `${layout} ${width} ${url}`;
        assert.ok(f.off < 6, `${where}: through the planet, ${f.off}`);
        assert.ok(f.cloud, where + ': not through the cloud');
        assert.deepStrictEqual([f.across, f.aimed, f.sweep], [true, true, 'fadeout'], where);
      }
    }
  }
  await p.setViewportSize({ width: 1280, height: 860 });
  await app('set:layout', 'featherfall');
  for (const [i, url] of ['youtube.com', 'roblox.com'].entries()) {
    await home();
    await p.click(`.planet[data-url="${url}"] .ball`, { force: true });
    // Held where it goes through.
    await p.evaluate(() => { const a = document.getElementById('comet').getAnimations()[0], c = document.getElementById('comet');
      const box = [...document.getAnimations()].filter((x) => x.effect.target.closest?.('#effects, #home'));
      const hit = parseFloat(document.querySelector('.puff').style.animationDelay) * 1000;
      for (const x of box) { x.pause(); x.currentTime = hit + 60; } });
    await shot('star-through-' + i);
  }
  await wait(2000);
  // Typing in the cloud keeps the old way, and with animations off there is no star.
  await home();
  await p.fill('#where', 'moon');
  await p.press('#where', 'Enter');
  assert.deepStrictEqual(await p.evaluate(() => [document.getElementById('comet').className, getComputedStyle(document.getElementById('cloud')).animationName]), ['abs', 'sweep']);
  await app('set:motion', 'false');
  await home();
  await p.click('.planet[data-url="youtube.com"] .ball', { force: true });
  assert.strictEqual(await p.locator('#comet').count(), 0);
  await app('set:motion', 'true');

  // A fresh install: nothing but the Add planet, from which the first shortcut comes.
  await home();
  await p.evaluate(() => { window.app.S.shortcuts = []; window.app.show(); });
  await wait(300);
  assert.strictEqual(await p.locator('#planets .planet').count(), 1);
  assert.strictEqual(await p.locator('#planets [data-do="add"]').count(), 1);
  await shot('home-empty');
  await p.click('#planets [data-do="add"]', { force: true });
  await p.fill('#newsite', 'reddit');
  await p.press('#newsite', 'Enter');
  await wait(1600);
  assert.strictEqual(await p.locator('.planet[data-url="reddit.com"]').count(), 1);
  await p.close();
}

// ---- The sizes of the address bar and of the tabs, and the advanced theme. ----
async function sizesAndColours(browser, errors) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  p.on('pageerror', (e) => errors.push(e.message));
  p.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await p.addInitScript(fakeApp, WORDS);
  await p.route('http://ff.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: HTML }));
  await p.goto('http://ff.test/');
  const wait = (ms) => p.waitForTimeout(ms);
  await wait(500);
  const app = async (cmd, arg = '') => { await p.evaluate(([c, a]) => window.app.command(c, a), [cmd, String(arg)]); await wait(80); };
  const shot = async (name) => shots && p.screenshot({ path: path.join(shots, name + '.png') });
  const last = () => p.evaluate(() => window.app.S.sent.filter((m) => !['suggest', 'hole', 'lookup'].includes(m[0])).at(-1));
  // src/look.rs `room` and `sized`, whose numbers its own tests check against the page's styles.
  const ROOMS = { chrome: [42, 46, 0, 0, 0], edge: [40, 44, 0, 46, 6], firefox: [48, 46, 0, 0, 0], brave: [44, 46, 0, 0, 0], opera: [44, 44, 48, 0, 0], operagx: [42, 46, 56, 0, 4] };
  const pageBox = (layout, vertical, bar, tab, [w, h]) => {
    const dh = (bar - 100) * 2 / 5, dt = (tab - 100) * 2 / 5;
    let left, top, right, bottom;
    if (layout === 'featherfall') [left, top, right, bottom] = [vertical ? 220 : 24, vertical ? 78 : 138, 24, 16];
    else { const [strip, th, sl, sr, gap] = ROOMS[layout]; [left, top, right, bottom] = [sl + gap + (vertical ? 220 : 0), (vertical ? 0 : strip) + th, sr + gap, gap]; }
    top += dh + (vertical ? 0 : dt); if (vertical) left += 2 * dt;
    return [left, top, w - left - right, h - top - bottom];
  };
  // Nothing of the bar or the tabs leaves the window, lies under the page or lies over another.
  const wrong = (box) => p.evaluate((page) => {
    const found = [...document.querySelectorAll('#tabs .tab, #tabs > .ib, #top .ib, #top .shield, #addr, #side .ib, #corner .ib')]
      .filter((e) => e.offsetWidth && getComputedStyle(e).visibility !== 'hidden').map((e) => {
        // The shield drawn larger than its button counts too: it covers what is beside it.
        const own = e.getBoundingClientRect(), art = e.matches('#top .shield') ? e.querySelector('svg').getBoundingClientRect() : own;
        const x = Math.min(own.left, art.left), y = Math.min(own.top, art.top);
        return [e.id || e.getAttribute('aria-label') || e.className, e, new DOMRect(x, y, Math.max(own.right, art.right) - x, Math.max(own.bottom, art.bottom) - y)];
      });
    const out = [];
    for (const [i, [name, e, r]] of found.entries()) {
      // A full column of tabs scrolls.
      const column = e.closest('body.vertical #tabs');
      if (!column && (r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1)) out.push(name + ' leaves the window');
      if (!column && r.left < page[0] + page[2] - 1 && r.right > page[0] + 1 && r.top < page[1] + page[3] - 1 && r.bottom > page[1] + 1) out.push(name + ' lies under the page');
      for (const [other, f, q] of found.slice(i + 1)) if (!e.contains(f) && !f.contains(e) && r.left < q.right - 3 && r.right > q.left + 3 && r.top < q.bottom - 3 && r.bottom > q.top + 3) out.push(name + ' over ' + other);
    }
    for (const sel of ['#tabs', '#top']) { const e = document.querySelector(sel), r = e.getBoundingClientRect();
      if (r.width && r.left < page[0] + page[2] - 1 && r.right > page[0] + 1 && r.top < page[1] + page[3] - 1 && r.bottom > page[1] + 1) out.push(sel + ' reaches under the page'); }
    return out;
  }, box);
  const height = (sel) => p.evaluate((sel) => document.querySelector(sel).getBoundingClientRect().height, sel);
  const width = (sel) => p.evaluate((sel) => document.querySelector(sel).getBoundingClientRect().width, sel);

  // Two sliders, each of which changes its own thing only.
  await p.evaluate(() => { window.app.S.settings.shooting_star = false; });
  await app('go', 'https://a.example/');
  await wait(1200);
  const before = { addr: await height('#addr'), tab: await height('#tabs .tab'), wide: await width('#tabs .tab') };
  assert.deepStrictEqual(before, { addr: 46, tab: 40, wide: 190 }, 'as ever until chosen');
  await app('set:bar_size', 150);
  assert.deepStrictEqual([await height('#addr'), await height('#tabs .tab'), await width('#tabs .tab')], [66, 40, 190], 'the bar alone');
  await app('set:bar_size', 100);
  await app('set:tab_size', 150);
  assert.deepStrictEqual([await height('#addr'), await height('#tabs .tab'), await width('#tabs .tab')], [46, 60, 285], 'the tabs alone');
  await app('set:tab_size', 100);
  await app('settings', 'look');
  await wait(600);
  for (const [key, v] of [['bar_size', 125], ['tab_size', 80]]) {
    await p.locator(`#settings [data-set="${key}"]`).fill(String(v));
    await wait(150);
    assert.deepStrictEqual(await last(), ['set:' + key, String(v)]);
    await p.click(`#settings [data-def="${key}"]`);
    await wait(150);
    assert.equal(await p.inputValue(`#settings [data-set="${key}"]`), '100', key + ': back to the default');
  }

  // Every layout, both ways round, large and small windows: the page is where the app puts it.
  for (const [w, h] of [[1280, 860], [760, 520]]) {
    for (const layout of ['featherfall', ...Object.keys(ROOMS)]) {
      for (const [bar, tab] of [[150, 150], [80, 80], [150, 80], [80, 150]]) {
        for (const vertical of [false, true]) {
          const where = `${layout} ${w} bar ${bar} tabs ${tab}${vertical ? ' down the side' : ''}`;
          await p.setViewportSize({ width: w, height: h });
          await p.evaluate(([layout, bar, tab, vertical]) => { const { S, command } = window.app;
            Object.assign(S.settings, { layout, bar_size: bar, tab_size: tab, vertical_tabs: vertical, motion: false, colorblind: bar === 80 }); S.panel = '';
            for (let i = S.tabs.length; i > 1; i--) command('close', ''); for (let i = 0; i < 4; i++) command('new', '');
            command('go', 'https://a.example/'); command('split', String(S.tabs[0].id)); }, [layout, bar, tab, vertical]);
          await wait(150);
          const box = pageBox(layout, vertical, bar, tab, [w, h]);
          assert.deepStrictEqual(await wrong(box), [], where);
          assert.ok(await width('#addr') >= 90, where + ': room to type in, ' + await width('#addr'));
          // The settings tab stands where a page would.
          await app('settings', 'look');
          const got = await p.locator('#settings').boundingBox();
          assert.deepStrictEqual([got.x, got.y, got.width, got.height].map(Math.round), box, where + ': settings');
          await app('close');
          if (w === 760 || bar === tab) {
            await app('go', 'https://a.example/');
            await p.evaluate((b) => { const e = document.createElement('div'); e.id = 'stand-in';
              e.style.cssText = `position:fixed;z-index:1;left:${b[0]}px;top:${b[1]}px;width:${b[2]}px;height:${b[3]}px;background:#f4f4f6`; document.body.append(e); }, box);
            await shot(`size-${layout}-${w}-${bar}-${tab}${vertical ? '-side' : ''}`);
            await p.evaluate(() => document.getElementById('stand-in').remove());
          }
        }
      }
      // A popup over the page is cut out of it, where it is now.
      await p.evaluate(() => { const { S, command } = window.app; S.settings.vertical_tabs = false; command('go', 'https://a.example/'); });
      await wait(150);
      await p.locator('#tabs .tab').first().click({ button: 'right' });
      await wait(400);
      const [menu, hole] = await p.evaluate(() => { const r = document.getElementById('tabmenu').getBoundingClientRect(); return [[r.left, r.top, r.width, r.height], window.app.S.hole]; });
      hole.split(' ').slice(0, 4).forEach((v, i) => assert.ok(Math.abs(v - menu[i]) <= 1, `${layout}: hole ${hole}, menu ${menu}`));
      await p.keyboard.press('Escape');
      // A tab is still dragged along the row.
      const first = await p.evaluate(() => window.app.S.tabs[0].id), from = await p.locator('#tabs .tab').first().boundingBox(), to = await p.locator('#tabs .tab').nth(2).boundingBox();
      await p.mouse.move(from.x + 20, from.y + from.height / 2);
      await p.mouse.down();
      await p.mouse.move(to.x + to.width - 3, to.y + to.height / 2, { steps: 6 });
      await p.mouse.up();
      await wait(150);
      assert.deepStrictEqual(await last(), ['tabmove', first + ' 2'], layout);
    }
  }
  await p.setViewportSize({ width: 1280, height: 860 });
  await p.evaluate(() => { const { S, command } = window.app; Object.assign(S.settings, { layout: 'featherfall', bar_size: 100, tab_size: 100, colorblind: false });
    for (let i = S.tabs.length; i > 0; i--) command('close', ''); });

  // The advanced theme: a theme like the others, whose rows are there only while it is chosen.
  await app('settings', 'look');
  await wait(600);
  assert.equal(await p.locator('#settings .adv *').count(), 0);
  await p.click('#settings [data-pick="theme:custom"]');
  await wait(300);
  const keys = await p.$$eval('#settings .adv input[type=color]', (l) => l.map((e) => e.dataset.set));
  assert.equal(keys.length, 32, 'every colour has a picker');
  assert.equal(await p.locator('#settings .adv .opt:not(:has([data-def]))').count(), 0);
  assert.equal(await p.locator('#settings .adv [data-pick^="layout:"]').count(), 7);
  await p.click('#settings .adv [data-pick="layout:edge"]');
  await wait(300);
  assert.deepStrictEqual(await last(), ['set:layout', 'edge']);
  await app('set:layout', 'featherfall');
  // Until a colour is chosen, nothing but the sky's picture differs from a plain night.
  const paint = () => p.evaluate(() => ['#top', '#addr', '#tabs', '#tabs .tab.on', '#settings', '#settings nav', '#settings .rows', 'body'].map((q) => {
    const c = getComputedStyle(document.querySelector(q)); return c.color + ' ' + c.backgroundColor; }));
  const plain = await paint();
  await app('set:theme', 'night');
  assert.deepStrictEqual(await paint(), plain);
  await app('set:theme', 'custom');
  // A colour shows while it is picked, is kept when let go, and Default puts it back.
  const colour = (sel, what = 'backgroundColor') => p.evaluate(([q, w]) => getComputedStyle(document.querySelector(q))[w], [sel, what]);
  await p.evaluate(() => { const i = document.querySelector('#settings [data-set="custom.bar"]'); i.value = '#224466'; i.dispatchEvent(new Event('input', { bubbles: true })); });
  assert.equal(await colour('#top'), 'rgb(34, 68, 102)', 'live');
  await p.locator('#settings [data-set="custom.bar"]').fill('#336699');
  await wait(200);
  assert.deepStrictEqual(await last(), ['set:custom.bar', '#336699']);
  await p.click('#settings [data-def="custom.bar"]');
  await wait(200);
  assert.deepStrictEqual(await last(), ['default', 'custom.bar']);
  assert.equal(await colour('#top'), 'rgb(32, 38, 90)');
  // Each colour alone reaches what it names.
  const SHOWS = { sky: ['body'], bar: ['#top'], bar_text: ['#top', 'color'], icon: ['#top .ib', 'color'], field: ['#addr'], field_text: ['#addr', 'color'], bar_edge: ['#top', 'boxShadow'],
    tab: ['#tabs .tab:not(.on)'], tab_text: ['#tabs .tab:not(.on)', 'color'], tab_on: ['#tabs .tab.on'], tab_on_text: ['#tabs .tab.on', 'color'], accent: ['#settings nav [aria-current]'],
    accent_text: ['#settings nav [aria-current]', 'color'], button: ['#settings .seg [aria-pressed=true]'], button_text: ['#settings .seg [aria-pressed=true]', 'color'],
    page: ['#settings'], card: ['#settings .rows'], page_text: ['#settings .spage h1', 'color'], page_soft_text: ['#settings .card h2', 'color'], page_line: ['#settings .rows>*+*', 'borderTopColor'],
    control_edge: ['#settings .def', 'borderTopColor'], nav: ['#settings nav'], nav_text: ['#settings nav button:not([aria-current])', 'color'] };
  await app('new');
  await app('go', 'https://b.example/');
  await app('settings', 'look');
  await wait(600);
  for (const [key, [sel, what]] of Object.entries(SHOWS)) {
    await app('set:custom.' + key, '#ff0102');
    await wait(350);
    assert.match(await colour(sel, what), /rgb\(255, 1, 2\)/, key);
    await app('default', 'custom.' + key);
  }
  await app('set:layout', 'chrome');
  await app('set:custom.bar_text', '#01ff02');
  await app('set:custom.tab_on_text', '#ff0102');
  await wait(350);
  assert.equal(await colour('#tabs .tab.on', 'color'), 'rgb(255, 1, 2)', 'the open tab keeps its own writing colour');
  await app('default', 'custom');
  await app('set:layout', 'featherfall');
  // Menus, over a page and in either mode.
  for (const dark of [false, true]) {
    await app('set:dark_sites', dark);
    await app('set:custom.menu', '#ff0102');
    await app('set:custom.menu_text', '#01ff02');
    await app('panel', 'menu');
    await wait(500);
    assert.deepStrictEqual([await colour('#panel'), await colour('#panel .row', 'color')], ['rgb(255, 1, 2)', 'rgb(1, 255, 2)'], 'menu, dark ' + dark);
    await app('panel', '');
    await app('default', 'custom');
  }
  // Home: the cloud and what stands on the sky.
  await app('new');
  await wait(1600);
  await app('set:custom.cloud', '#ff0102');
  await app('set:custom.cloud_text', '#01ff02');
  await app('set:custom.home_text', '#0201ff');
  await wait(400);
  assert.deepStrictEqual([await colour('.cloudsvg .body', 'fill'), await colour('#where', 'color'), await colour('.planet span', 'color')], ['rgb(255, 1, 2)', 'rgb(1, 255, 2)', 'rgb(2, 1, 255)']);
  await app('default', 'custom');
  await app('close');

  // The ready-made colours: every one names every colour, and its writing can be read.
  await app('settings', 'look');
  await wait(600);
  const lum = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((t, v, i) => t + v * [0.2126, 0.7152, 0.0722][i], 0);
  const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
  const PAIRS = [['home_text', 'sky'], ['cloud_text', 'cloud'], ['bar_text', 'bar'], ['bar_text', 'sky'], ['icon', 'bar'], ['icon', 'sky'], ['field_text', 'field'], ['bar_text', 'hover'], ['tab_text', 'tab'], ['tab_text', 'bar'],
    ['tab_on_text', 'tab_on'], ['accent_text', 'accent'], ['button_text', 'button'], ['menu_text', 'menu'], ['menu_soft_text', 'menu'], ['menu_text', 'menu_hover'], ['page_text', 'page'],
    ['page_text', 'card'], ['page_soft_text', 'page'], ['page_soft_text', 'card'], ['nav_text', 'nav']];
  const poor = [];
  for (const name of ['daylight', 'forest', 'rose', 'contrast']) {
    await p.click(`#settings [data-do="preset:${name}"]`);
    await wait(400);
    const [cmd, arg] = await last(), chosen = JSON.parse(arg);
    assert.equal(cmd, 'set:custom');
    assert.deepStrictEqual(Object.keys(chosen), keys.map((k) => k.slice(7)), name);
    for (const [text, back] of PAIRS) if (contrast(chosen[text], chosen[back]) < 4.5) poor.push(`${name}: ${text} on ${back} ${contrast(chosen[text], chosen[back]).toFixed(1)}`);
    await shot(`advanced-${name}-settings`);
    await p.evaluate(() => document.querySelector('#settings .adv').scrollIntoView());
    await shot(`advanced-${name}-rows`);
    await app('go', 'https://c.example/');
    await app('panel', 'menu');
    await wait(500);
    await shot(`advanced-${name}-menu`);
    await app('panel', '');
    await p.locator('#tabs .tab').first().click({ button: 'right' });
    await wait(300);
    await shot(`advanced-${name}-tabmenu`);
    await p.keyboard.press('Escape');
    await app('new');
    await wait(1600);
    await shot(`advanced-${name}-home`);
    for (const layout of ['chrome', 'operagx']) { await app('set:layout', layout); await app('go', 'https://d.example/'); await wait(500); await shot(`advanced-${name}-${layout}`); await app('home'); await wait(300); }
    await app('set:layout', 'featherfall');
    await app('close');
    await app('settings', 'look');
    await wait(600);
  }
  assert.deepStrictEqual(poor, []);
  // A private tab keeps its own look; all of them go back at once; another theme takes no colour along.
  await app('private');
  await wait(300);
  assert.equal(await colour('body'), 'rgb(19, 15, 48)');
  await app('close');
  await app('settings', 'look');
  await wait(600);
  await app('set:theme', 'night');
  assert.equal(await colour('#top'), 'rgb(32, 38, 90)');
  assert.equal(await p.locator('#settings .adv *').count(), 0);
  await app('set:theme', 'custom');
  await wait(200);
  await p.click('#settings [data-def="custom"]');
  await wait(300);
  assert.deepStrictEqual(await last(), ['default', 'custom']);
  assert.deepStrictEqual(await paint(), plain);
  await p.close();
}

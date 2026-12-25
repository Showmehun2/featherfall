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

// What src/app.rs does with the page's messages, as far as the page can tell.
function fakeApp() {
  const S = {
    settings: { theme: 'night', search: 'duckduckgo', blocker: true, cookie_popups: true, block_permissions: true, strict_tracking: true,
      do_not_track: true, clean_links: true, sleep_after: 30, close_after: 300, round: true, motion: true, share_processes: false,
      restore_tabs: false, clear_on_close: false, dark_sites: true, extensions: false, proxy_on: false, proxy: '', corners: 32, planet_size: 100,
      vertical_tabs: false, dark_pages: false, update_check: true, language: 'en',
      accent: '', own_sky: '#0d1130', own_bar: '#20265a', stars: true, shooting_star: true, clock: false },
    names: {},
    shortcuts: ['youtube.com', 'tiktok.com', 'instagram.com', 'roblox.com', 'wikipedia.org'],
    tabs: [], marks: [], seen: [], query: '', current: 0, next: 1, panel: '', icons: {}, memory: 212, sent: [], extensions: ['A <b>bad</b> name'],
  };
  const tab = () => S.tabs.find((t) => t.id === S.current);
  const newTab = (priv) => {
    if (S.tabs.length >= 12) return;
    S.tabs.push({ id: S.next, url: '', last: '', title: '', private: priv, asleep: false, reveal: 0 });
    S.current = S.next++;
  };
  const show = () => {
    const t = tab();
    if (!t) return;
    window.ff.apply(JSON.parse(JSON.stringify({
      page: !!t.url && !t.reveal,
      tabs: S.tabs.map((x) => ({ id: x.id, title: x.title, host: x.url.replace(/^.*?:\/\//, '').split(/[/?#]/)[0],
        asleep: x.asleep, muted: x.muted, sound: x.sound, private: x.private, pinned: !!x.pinned, group: x.group || '', split: S.split === x.id, current: x.id === S.current })),
      groups: S.groups || {}, update: S.update || null, updateState: S.updateState || null, qr: S.panel === 'qr' && t.url ? { size: 3, path: 'M0 0h1v1h-1z' } : null,
      bookmarked: S.marks.some((m) => m.url === t.url),
      icons: S.icons, names: S.names, siteOff: !!S.siteOff, url: t.url, blocked: t.url ? 7 : 0, memory: S.memory, shortcuts: S.shortcuts, settings: S.settings,
      panel: S.panel || null, downloads: S.panel === 'downloads' ? S.downloads || [] : [], extensions: S.panel === 'extensions' ? S.extensions : [],
    })));
  };
  const has = (e, q) => (e.url + ' ' + e.title).toLowerCase().includes(q.toLowerCase());
  const found = () => { if (S.panel === 'history' || S.panel === 'bookmarks')
    window.ff.found(S.panel, (S.panel === 'history' ? S.seen : S.marks).filter((e) => has(e, S.query)), {}); };
  const command = (cmd, arg) => {
    S.sent.push([cmd, arg]);
    let t = tab();
    if (cmd === 'go' && arg.trim()) {
      const star = !t.url && S.settings.motion && S.settings.shooting_star;
      t.url = t.last = /^https?:/.test(arg) ? arg : arg.includes('.') ? 'https://' + arg : 'https://duckduckgo.com/?q=' + encodeURIComponent(arg);
      if (star) { t.reveal = 1; setTimeout(() => { t.reveal = 0; show(); }, 1500); }
      if (!t.private) S.seen = [{ url: t.url, title: '' }, ...S.seen.filter((e) => e.url !== t.url)];
    } else if (cmd === 'bookmark') { if (t.url) S.marks = S.marks.some((m) => m.url === t.url) ? S.marks.filter((m) => m.url !== t.url) : [{ url: t.url, title: '<b>marked</b>' }, ...S.marks]; }
    else if (cmd === 'history') { S.panel = S.panel === 'history' ? '' : 'history'; }
    else if (cmd === 'lookup') { S.query = arg; found(); }
    else if (cmd === 'forget') { if (S.panel === 'history') S.seen = S.seen.filter((e) => e.url !== arg); else S.marks = S.marks.filter((e) => e.url !== arg); found(); }
    else if (cmd === 'clearhistory') { S.seen = []; found(); }
    else if (cmd === 'suggest') window.ff.suggest(arg, arg ? [...S.marks, ...S.seen.filter((e) => !S.marks.some((m) => m.url === e.url))].filter((e) => has(e, arg)).slice(0, 6) : [], {});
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
    else if (cmd === 'group') tab().group = arg;
    else if (cmd === 'groupname') (S.groups ||= {})[tab().group] = arg;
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

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.addInitScript(fakeApp);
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
  assert.notEqual(await page.evaluate(() => getComputedStyle(document.querySelector('image.favicon')).clipPath), 'none', 'a site picture sits round on its planet');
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

  // Menu and every panel.
  await menu();
  await shot('menu');
  const orbs = () => page.evaluate(() => { const rows = [...document.querySelectorAll('#panel .row')]; return [rows.length > 8, rows.filter((r) => !r.querySelector('.orb svg')).map((r) => r.textContent)]; });
  assert.deepStrictEqual(await orbs(), [true, []], 'every menu row has its little planet');
  await page.evaluate(() => { window.row = document.querySelector('#panel .row'); window.row.focus(); window.app.S.memory = 333; window.app.show(); });
  assert.equal(await page.evaluate(() => window.row.isConnected && document.activeElement === window.row), true, 'memory does not redraw the menu');
  assert.equal(await page.textContent('#panel .mem'), '333 MB');
  for (const v of ['theme', 'privacy', 'settings', 'extensions', 'picture']) {
    await press(`#panel [data-do="panel:${v}"]`);
    await wait(400);
    await inWindow('#panel');
    await shot('panel-' + v);
    if (v === 'extensions') assert.equal(await page.textContent('#panel li'), 'A <b>bad</b> name');
    await press('#panel [data-do="panel:menu"]');
  }

  // Every toggle turns over and back; focus stays on it.
  for (const [panel, names] of [['privacy', ['blocker', 'cookie_popups', 'do_not_track', 'block_permissions', 'strict_tracking', 'clean_links', 'clear_on_close']],
    ['customise', ['stars', 'shooting_star', 'clock']], ['settings', ['motion', 'share_processes', 'restore_tabs', 'proxy_on', 'dark_sites']], ['extensions', ['extensions']]]) {
    await press(`#panel [data-do="panel:${panel}"]`);
    for (const name of names) {
      const was = await page.evaluate((n) => window.app.S.settings[n], name);
      await press(`#panel [data-do^="set:${name}:"]`);
      assert.equal(await page.evaluate((n) => window.app.S.settings[n], name), !was, name);
      await press(`#panel [data-do^="set:${name}:"]`);
    }
    await press('#panel [data-do="panel:menu"]');
  }
  await press('#panel [data-do="panel:privacy"]');
  await press('#panel [data-do="clear"]');
  assert.deepStrictEqual(await last(), ['clear', '']);
  await press('#panel [data-do="panel:menu"]');
  await press('#panel [data-do="panel:downloads"]');
  await press('#panel [data-do="downloads"]');
  assert.deepStrictEqual(await last(), ['downloads', '']);
  await press('#panel [data-do="panel:menu"]');
  await press('#panel [data-do="panel:extensions"]');
  await press('#panel [data-do="extfolder"]');
  assert.deepStrictEqual(await last(), ['extfolder', '']);
  await press('#panel [data-do="panel:menu"]');

  // Settings lists and the proxy field.
  await press('#panel [data-do="panel:settings"]');
  await press('#panel [data-do="panel:search"]');
  await press('#panel [data-do="set:search:brave"]');
  await press('#panel [data-do="panel:settings"]');
  await press('#panel [data-do="panel:sleep"]');
  await press('#panel [data-do="set:sleep_after:0"]');
  await press('#panel [data-do="panel:settings"]');
  await page.fill('#proxy input', '10.0.0.1:8080');
  await page.evaluate(() => window.app.show());
  assert.equal(await page.inputValue('#proxy input'), '10.0.0.1:8080', 'typing survives a new state');
  await page.press('#proxy input', 'Enter');
  await wait(100);
  assert.equal(await page.evaluate(() => window.app.S.settings.proxy), '10.0.0.1:8080');

  // Themes: each shows its sky only, and only that sky moves.
  await press('#panel [data-do="panel:menu"]');
  await press('#panel [data-do="panel:theme"]');
  for (const t of ['aurora', 'sea', 'sunset', 'fireflies', 'blossom', 'night']) {
    await press(`#panel [data-do="set:theme:${t}"]`);
    await wait(900);
    const skies = await page.evaluate(() => [...document.querySelectorAll('.stars > .scene, .stars > .aurora')]
      .filter((e) => getComputedStyle(e).visibility === 'visible').map((e) => e.classList.contains('aurora') ? 'aurora' : e.classList[1]));
    assert.deepStrictEqual(skies, t === 'night' ? [] : [t]);
    assert.equal(await visible('#luna'), t === 'night', 'the moon belongs to the starry night: ' + t);
    await shot('theme-' + t);
  }
  await page.keyboard.press('Escape');
  await wait(100);
  assert.equal(await visible('#panel'), false);
  await menu();
  await page.mouse.click(30, 300);
  await wait(100);
  assert.equal(await visible('#panel'), false, 'a click elsewhere closes the menu');

  // Background picture: made no larger than a screen.
  const big = await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 4000; c.height = 3000;
    const g = c.getContext('2d'); g.fillStyle = '#386'; g.fillRect(0, 0, 4000, 3000); return c.toDataURL('image/png').split(',')[1]; });
  await menu();
  await press('#panel [data-do="panel:picture"]');
  await page.setInputFiles('#pick', { name: 'big.png', mimeType: 'image/png', buffer: Buffer.from(big, 'base64') });
  await page.waitForFunction(() => document.body.classList.contains('photo'));
  assert.deepStrictEqual(await page.evaluate(async () => { const i = document.getElementById('photo'); await i.decode(); return [i.naturalWidth, i.naturalHeight]; }), [1333, 1000]);
  await shot('picture');
  await page.setInputFiles('#pick', { name: 'x.png', mimeType: 'image/png', buffer: Buffer.from('nonsense') });
  await wait(200);
  assert.match(await page.textContent('#panel label'), /Not a picture/);
  await press('#panel [data-do="nopicture"]');
  assert.equal(await page.evaluate(() => document.body.classList.contains('photo')), false);
  await page.keyboard.press('Escape');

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
  assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector('.stars .petal')).animationPlayState), 'paused');
  await shot('page');
  // Above the bar, small: the page has not covered the night.
  await wait(900);
  assert.equal(await page.evaluate(() => { const m = document.getElementById('luna').getBoundingClientRect(), t = document.getElementById('top').getBoundingClientRect(); return m.width > 16 && m.bottom <= t.top; }), true);
  await menu();
  assert.deepStrictEqual(await orbs(), [true, []]);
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
  await press('#top [data-do="back"]');
  assert.equal(await visible('#cloud'), true);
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
  assert.equal(await count('#suggest button'), 1);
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
  await page.evaluate(() => { for (let i = 0; i < 15; i++) window.app.command('new', ''); const t = window.app.S.tabs;
    t[0].asleep = true; t[0].url = 'https://a-very-long-name-for-a-site.example/x'; t[0].title = 'A very long title that cannot possibly fit in a tab'; window.app.show(); });
  await wait(900);
  assert.equal(await count('#tabs .tab'), 12);
  await shot('twelve-tabs');

  // Sizes.
  for (const [w, h] of [[760, 520], [1024, 700], [1280, 860], [1920, 1080], [2560, 1440]]) {
    await page.setViewportSize({ width: w, height: h });
    await wait(1400);
    await inWindow('#tabs, #tabs .tab, #tabs .ib, #bottom .bar, #planets .planet svg, #cloud');
    const width = await page.evaluate(() => [document.getElementById('tabs').offsetWidth, document.querySelector('#tabs .tab').offsetWidth]);
    assert.ok(width[0] > Math.min(w - 60, 900), `${w}: the rail uses the window, ${width}`);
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

  // Bookmarks and settings files are read by the page and sent as text.
  await page.evaluate(() => window.app.command('panel', 'move'));
  await wait(200);
  await page.setInputFiles('#panel [data-send="importbookmarks"]', { name: 'b.html', mimeType: 'text/html', buffer: Buffer.from('<a href="https://a.example">A</a>') });
  await wait(200);
  assert.deepStrictEqual(await last(), ['importbookmarks', '<a href="https://a.example">A</a>']);
  await press('#panel [data-do="exportsettings"]');
  assert.deepStrictEqual(await last(), ['exportsettings', '']);
  await page.evaluate(() => window.ff.note('<b>done</b>'));
  assert.equal(await page.textContent('#panel .note'), '<b>done</b>');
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
  await key('#panel [data-do="panel:privacy"]');
  assert.equal(await focused(), 'Back');
  await key('#panel [data-do^="set:cookie_popups"]');
  assert.match(await focused(), /^set:cookie_popups/, 'a changed switch keeps focus');
  assert.equal(await page.getAttribute('#panel [data-do^="set:cookie_popups"]', 'role'), 'switch');
  await key(null, 'Escape');
  assert.equal(await focused(), 'Menu', 'closing gives focus back');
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
  await menu();
  await press('#panel [data-do="panel:customise"]');
  const slide = (name, value) => page.evaluate(([n, v]) => { const i = document.querySelector(`#panel [data-set="${n}"]`); i.focus(); i.value = v;
    i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); }, [name, value]);
  const planet = async () => (await page.locator('[data-url="youtube.com"] svg').boundingBox()).width;
  const small = await planet();
  await slide('planet_size', '130');
  await slide('corners', '0');
  await slide('accent', '#ff8800');
  await wait(400);
  assert.ok(await planet() > small * 1.2);
  assert.equal(await look('#tabs .tab.on', 'borderRadius'), '0px');
  assert.equal(await look('#tabs .tab.on', 'backgroundColor'), 'rgb(255, 136, 0)');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.set), 'accent', 'focus stays on the control');
  await press('#panel [data-do^="set:clock:"]');
  assert.match(await page.textContent('#clock'), /\d\d.\d\d/);
  await press('#panel [data-do^="set:stars:"]');
  assert.equal(await look('.stars > circle', 'display'), 'none');
  await inWindow('#panel');
  await shot('customise');
  await press('#panel [data-do="panel:shortcuts"]');
  const order = () => page.evaluate(() => window.app.S.shortcuts.slice());
  const before = await order();
  await press('#panel .sort:nth-of-type(1) [data-do="move:0:1"]');
  assert.deepStrictEqual((await order()).slice(0, 2), [before[1], before[0]]);
  await page.fill('#panel .sort input >> nth=0', 'My <b>videos</b>');
  await page.press('#panel .sort input >> nth=0', 'Tab');
  await wait(100);
  const first = (await order())[0];
  assert.equal(await page.textContent(`.planet[data-url="${first}"] span`), 'My <b>videos</b>');
  await shot('shortcuts');
  await page.keyboard.press('Escape');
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
  await menu();
  await press('#panel [data-do="panel:theme"]');
  assert.equal(await count('#panel input[type=color]'), 2);
  await shot('theme-own');
  await page.keyboard.press('Escape');
  await page.evaluate(() => window.app.command('private', ''));
  await wait(600);
  assert.equal(await look('#tabs', 'backgroundColor'), 'rgb(50, 36, 103)');
  // Without the shooting star the page comes at once.
  await page.evaluate(() => { window.app.command('set:shooting_star', 'false'); });
  await click('.planet[data-url] .ball');
  await wait(150);
  assert.equal(await count('#comet'), 0);
  assert.equal(await visible('#top'), true);

  // Tabs are pinned from the menu or with a right click, and dragged along the row.
  await page.evaluate(() => { window.app.command('new', ''); window.app.command('go', 'https://example.com/'); });
  await wait(900);
  const ids = () => page.evaluate(() => window.app.S.tabs.map((t) => t.id));
  const row = await ids(), newest = row[row.length - 1];
  await menu();
  await press('#panel [data-do="pip"]');
  assert.deepStrictEqual(await page.evaluate(() => window.app.S.sent.at(-1)), ['pip', '']);
  await menu();
  await press('#panel [data-do="screenshot"]');
  assert.deepStrictEqual(await page.evaluate(() => window.app.S.sent.at(-1)), ['screenshot', '']);
  await menu();
  await press('#panel [data-do="pin"]');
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
  await wait(300);
  assert.equal(await count('#tabs .tab.pin'), 0);

  // Groups, split screen, QR code, tabs down the side and Hungarian.
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.evaluate(() => { window.app.command('new', ''); window.app.command('go', 'https://a.example/'); window.app.command('new', ''); window.app.command('go', 'https://b.example/'); });
  await wait(1900);
  await page.evaluate(() => window.app.command('panel', 'group'));
  await press('#panel [data-do="group:green"]');
  await page.fill('#gname', 'School');
  await page.press('#gname', 'Enter');
  await wait(200);
  assert.equal(await page.textContent('#tabs .gname'), 'School');
  await page.evaluate(() => window.app.command('panel', 'split'));
  await press('#panel [data-do^="split:"]');
  assert.equal(await count('#tabs .tab.split'), 1);
  await page.evaluate(() => window.app.command('panel', 'qr'));
  await wait(400);
  assert.equal(await count('#panel svg.qr path'), 1);
  await shot('qr');
  await page.evaluate(() => { window.app.command('set:vertical_tabs', 'true'); window.app.command('set:language', 'hu'); window.app.command('panel', 'menu'); });
  await wait(1400);
  const rail = await page.locator('#tabs').boundingBox();
  assert(rail.width < 230 && rail.height > 150 && rail.height < 500, 'the tabs stand down the side, in a rail as long as they are');
  assert((await page.textContent('#panel')).includes('Olvasó nézet'));
  await shot('vertical-hu');
  await page.evaluate(() => window.app.command('panel', 'settings'));
  await wait(400);
  assert((await page.textContent('#panel')).includes('Lapok oldalt'));
  await shot('settings-hu');
  await page.evaluate(() => window.app.command('set:language', 'en'));
  await wait(300);
  assert((await page.textContent('#panel')).includes('Tabs down the side'), 'English comes back');
  assert.equal(await page.getAttribute('#tabs>.ib', 'aria-label'), 'New tab');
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

  // How long a sleeping tab is kept.
  await page.evaluate(() => window.app.command('panel', 'settings'));
  await wait(300);
  await press('#panel [data-do="panel:close"]');
  await press('#panel [data-do="set:close_after:1200"]');
  assert.equal(await page.evaluate(() => window.app.S.settings.close_after), '1200');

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

  assert.deepStrictEqual(errors, []);
  console.log('all checks passed');
  await browser.close();
})().catch((e) => { console.error(e.stack || e); process.exit(1); });

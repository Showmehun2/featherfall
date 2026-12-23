// Measures the memory of a Chromium with a handful of real pages open, once per
// variant of switches, variants taking turns so that a site changing during the
// run hurts all of them alike.
//
//   node tools/ram/measure.js [--runs 5] [--only name,name] [--out results.json]
//                             [--block]
//
// --block turns the blocker on under every variant, not only under "blocker".
// Needs Linux (/proc), Node and Playwright. CHROMIUM=path picks another browser.
// Memory is the PSS of the browser's whole process tree (shared pages divided by
// their users). HTTPS_PROXY is honoured.
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const http = require('http');
const net = require('net');
const os = require('os');
const path = require('path');

const PAGES = [
  'https://en.wikipedia.org/wiki/Stork',
  'https://en.wikipedia.org/wiki/Feather',
  'https://news.ycombinator.com/',
  'https://www.bbc.com/news',
  'https://www.theverge.com/',
  'https://developer.mozilla.org/en-US/',
];

const VARIANTS = {
  baseline: [],
  'limit-4': ['--renderer-process-limit=4'],
  'limit-1': ['--renderer-process-limit=1'],
  'process-per-site': ['--process-per-site'],
  'no-site-isolation': ['--disable-site-isolation-trials', '--disable-features=IsolateOrigins,site-per-process'],
  'optimize-for-size': ['--js-flags=--optimize-for-size'],
  'small-young-gen': ['--js-flags=--max-semi-space-size=1'],
  'lite-mode': ['--js-flags=--lite-mode'],
  'low-end-device': ['--enable-low-end-device-mode'],
  'no-spare-bfcache': ['--disable-features=BackForwardCache,SpareRendererForSitePerProcess,Prerender2'],
  'in-process-gpu': ['--in-process-gpu'],
  'quiet': ['--disable-background-networking', '--disable-sync', '--disable-domain-reliability', '--disable-component-update'],
  blocker: [],
  combined: ['--renderer-process-limit=4', '--js-flags=--optimize-for-size', '--disable-features=SpareRendererForSitePerProcess'],
};

const arg = (name, fallback) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? fallback : process.argv[i + 1];
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// A page with a busy or dead renderer must not stop the whole run.
const within = (ms, promise, fallback) => Promise.race([promise, sleep(ms).then(() => fallback)]).catch(() => fallback);
const median = (a) => { const s = [...a].sort((x, y) => x - y); const m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };

// Plain "||domain^" rules of EasyList and EasyPrivacy. A stand-in for the real
// engine: it blocks fewer requests than adblock-rust would.
async function blockedDomains() {
  const out = new Set();
  for (const list of ['easylist', 'easyprivacy']) {
    const text = execFileSync('curl', ['-sSL', '--fail', `https://easylist.to/easylist/${list}.txt`], { maxBuffer: 1 << 25 }).toString();
    for (const line of text.split('\n')) {
      const m = line.match(/^\|\|([a-z0-9.-]+\.[a-z]+)\^(\$third-party)?$/);
      if (m) out.add(m[1]);
    }
  }
  return [...out];
}

// Every variant goes through a small local proxy of our own, so that they differ
// only in what it refuses. Refusing costs the browser nothing extra, and unlike
// request interception leaves its HTTP cache alone.
function filterProxy(domains) {
  const blocked = new Set(domains);
  const refused = (host) => {
    for (let h = host; h.includes('.'); h = h.slice(h.indexOf('.') + 1)) if (blocked.has(h)) return true;
    return false;
  };
  const up = process.env.HTTPS_PROXY ? new URL(process.env.HTTPS_PROXY) : null;
  const server = http.createServer((req, res) => {
    let url;
    try { url = new URL(req.url); } catch { res.destroy(); return; }
    if (refused(url.hostname)) { res.writeHead(403); res.end(); return; }
    const out = http.request(up
      ? { host: up.hostname, port: up.port, path: req.url, method: req.method, headers: req.headers }
      : { host: url.hostname, port: url.port || 80, path: url.pathname + url.search, method: req.method, headers: req.headers },
    (r) => { res.writeHead(r.statusCode, r.headers); r.pipe(res); });
    out.on('error', () => res.destroy());
    req.pipe(out);
  });
  server.on('connect', (req, client, head) => {
    const [host, port] = req.url.split(':');
    client.on('error', () => {});
    if (refused(host)) { client.end('HTTP/1.1 403 Forbidden\r\n\r\n'); return; }
    const tunnel = net.connect(up ? Number(up.port) : Number(port), up ? up.hostname : host, () => {
      if (up) tunnel.write(`CONNECT ${req.url} HTTP/1.1\r\nHost: ${req.url}\r\n\r\n`);
      else client.write('HTTP/1.1 200 Connection Established\r\n\r\n');
      tunnel.write(head);
      // With an upstream proxy its own answer to CONNECT passes through to the browser.
      client.pipe(tunnel).pipe(client);
    });
    tunnel.on('error', () => client.destroy());
    client.on('close', () => tunnel.destroy());
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => r(server)));
}

function tree(root) {
  const kids = new Map();
  for (const name of fs.readdirSync('/proc')) {
    if (!/^\d+$/.test(name)) continue;
    try {
      const stat = fs.readFileSync(`/proc/${name}/stat`, 'utf8');
      const parent = Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1]);
      (kids.get(parent) || kids.set(parent, []).get(parent)).push(Number(name));
    } catch { /* it ended meanwhile */ }
  }
  const out = [root];
  for (let i = 0; i < out.length; i++) out.push(...(kids.get(out[i]) || []));
  return out;
}

function memory(root) {
  const sum = { total: 0, private: 0, processes: 0, renderers: 0, renderer: 0, gpu: 0 };
  for (const pid of tree(root)) {
    try {
      const rollup = fs.readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
      const cmd = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8');
      const kb = (key) => Number((rollup.match(new RegExp(`^${key}:\\s+(\\d+)`, 'm')) || [0, 0])[1]);
      const pss = kb('Pss') / 1024;
      sum.total += pss;
      sum.private += (kb('Private_Clean') + kb('Private_Dirty')) / 1024;
      sum.processes += 1;
      if (cmd.includes('--type=renderer')) { sum.renderers += 1; sum.renderer += pss; }
      if (cmd.includes('--type=gpu-process')) sum.gpu += pss;
    } catch { /* it ended meanwhile */ }
  }
  return sum;
}

async function open(flags, proxy) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'ram-'));
  const child = spawn(process.env.CHROMIUM || chromium.executablePath(), [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--no-first-run', '--no-default-browser-check', '--window-size=1280,800',
    '--mute-audio', `--proxy-server=http://127.0.0.1:${proxy.address().port}`,
    ...(process.getuid() === 0 ? ['--no-sandbox'] : []),
    ...flags, 'about:blank',
  // Some Playwright images wrap chromium in a script that adds a V8 flag to every
  // launch; this is its documented way of asking for stock behaviour.
  ], { stdio: 'ignore', detached: true, env: { ...process.env, CHROMIUM_LAZY_SOURCE_POSITIONS: '1' } });
  const portFile = path.join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 200 && !fs.existsSync(portFile); i++) await sleep(50);
  await sleep(200);
  const port = fs.readFileSync(portFile, 'utf8').split('\n')[0];
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const context = browser.contexts()[0];
  const close = async () => {
    await within(10000, browser.close());
    // The whole process group: a helper left alive would skew the next variant
    // and write into the profile while it is being removed.
    try { process.kill(-child.pid, 'SIGKILL'); } catch { /* already gone */ }
    await sleep(1000);
    try { fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5 }); } catch (e) { console.error('left behind:', profile, e.code); }
  };
  return { child, context, close };
}

async function load(context) {
  const first = context.pages()[0];
  const pages = [first];
  for (let i = 1; i < PAGES.length; i++) pages.push(await context.newPage());
  let failed = 0;
  // One after another: parallel loads make the timing, and so the ads, more random.
  for (let i = 0; i < pages.length; i++) {
    await pages[i].bringToFront();
    await pages[i].goto(PAGES[i], { waitUntil: 'load', timeout: 30000 }).catch(() => { failed += 1; });
    await within(5000, pages[i].mouse.wheel(0, 2000));
    await sleep(1500);
  }
  return { pages, failed };
}

async function main() {
  const runs = Number(arg('--runs', 5));
  const only = arg('--only', '');
  const names = Object.keys(VARIANTS).filter((n) => !only || only.split(',').includes(n));
  const plain = await filterProxy([]);
  const blocking = await filterProxy(await blockedDomains());
  const results = Object.fromEntries(names.map((n) => [n, []]));
  for (let run = 0; run < runs; run++) {
    for (const name of names) {
      const b = await open(VARIANTS[name], name === 'blocker' || process.argv.includes('--block') ? blocking : plain);
      // Kill a browser that hangs; everything waiting on it then fails.
      const watchdog = setTimeout(() => { try { process.kill(-b.child.pid, 'SIGKILL'); } catch { /* gone */ } }, 240000);
      try {
        const { pages, failed } = await load(b.context);
        await sleep(15000);
        const samples = [];
        for (let i = 0; i < 3; i++) { samples.push(memory(b.child.pid)); await sleep(2000); }
        const m = Object.fromEntries(Object.keys(samples[0]).map((k) => [k, median(samples.map((s) => s[k]))]));
        const alive = await Promise.all(pages.map((p) => within(10000, p.evaluate(() => document.body.innerText.length > 100), false)));
        m.failed = failed;
        m.alive = alive.filter(Boolean).length;
        results[name].push(m);
        console.log(run, name, Math.round(m.total), 'MB', m.processes, 'proc', m.renderers, 'rend', m.alive, 'alive', failed, 'failed');
      } catch (e) {
        console.log(run, name, 'run failed:', e.message.split('\n')[0]);
      }
      clearTimeout(watchdog);
      await b.close();
      fs.writeFileSync(arg('--out', 'results.json'), JSON.stringify(results, null, 1));
    }
  }
  plain.close();
  blocking.close();
  console.log('\n| variant | runs | median total MB | range | private MB | renderers | pages alive |\n|---|---|---|---|---|---|---|');
  for (const name of names) {
    const r = results[name];
    if (!r.length) continue;
    const col = (k) => r.map((m) => m[k]);
    console.log(`| ${name} | ${r.length} | ${Math.round(median(col('total')))} | ${Math.round(Math.min(...col('total')))}–${Math.round(Math.max(...col('total')))} | ${Math.round(median(col('private')))} | ${median(col('renderers'))} | ${median(col('alive'))}/${PAGES.length} |`);
  }
}

module.exports = { PAGES, open, load, memory, filterProxy, blockedDomains, sleep, within, median };
if (require.main === module) main().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });

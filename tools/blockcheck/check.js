// Loads public front pages in headless Chromium, stopping what Featherfall's blocker would
// stop, and says what was stopped and whether the page still looks like itself.
//
//   cargo build --release
//   node check.js <folder with easylist.txt, easyprivacy.txt, cookies.txt> [out folder]
//
// No sign-ins, two loads with the blocker and one without. A site that shows a bot check is
// left alone.
const { chromium } = require('playwright');
const { spawn } = require('node:child_process');
const readline = require('node:readline');
const fs = require('node:fs');
const path = require('node:path');

const SITES = {
  youtube: 'https://www.youtube.com/',
  tiktok: 'https://www.tiktok.com/',
  instagram: 'https://www.instagram.com/',
  roblox: 'https://www.roblox.com/',
  wikipedia: 'https://en.wikipedia.org/wiki/Main_Page',
  google_signin: 'https://accounts.google.com/',
  reddit: 'https://www.reddit.com/',
  news: 'https://www.bbc.com/news',
};

const [lists, outDir = 'out'] = process.argv.slice(2);
if (!lists) throw new Error('give the folder with the filter lists');
const only = process.env.ONLY ? process.env.ONLY.split(',') : Object.keys(SITES);

const bin = process.env.BLOCKCHECK_BIN || path.join(__dirname, 'target/release/blockcheck');
const engine = spawn(bin, [lists], { stdio: ['pipe', 'pipe', 'inherit'] });
const waiting = [];
readline.createInterface({ input: engine.stdout }).on('line', (l) => waiting.shift()(JSON.parse(l)));
const ask = (q) => new Promise((done) => { waiting.push(done); engine.stdin.write(JSON.stringify(q) + '\n'); });

// The same names as kind() in src/win.rs.
const KINDS = {
  document: 'subdocument', stylesheet: 'stylesheet', image: 'image', media: 'media',
  font: 'font', script: 'script', xhr: 'xmlhttprequest', fetch: 'xmlhttprequest',
  websocket: 'websocket', ping: 'ping',
};

async function load(browser, name, url, blocking) {
  // Service workers would fetch past the interception.
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, serviceWorkers: 'block' });
  const page = await context.newPage();
  const stopped = [], errors = [];
  let total = 0, top = url;
  page.on('pageerror', (e) => errors.push(e.message.slice(0, 160)));
  await context.route('**/*', async (route) => {
    const request = route.request();
    total++;
    const main = request.isNavigationRequest() && request.frame() === page.mainFrame();
    if (main) top = request.url();
    const kind = KINDS[request.resourceType()] || 'other';
    if (blocking && !main && await ask({ ask: 'request', url: request.url(), page: top, kind })) {
      stopped.push({ kind, url: request.url() });
      return route.abort('blockedbyclient').catch(() => {});
    }
    return route.continue().catch(() => {});
  });
  const result = { blocking, stopped, errors };
  try {
    const response = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 45000 });
    result.status = response && response.status();
    if (blocking) {
      const script = await ask({ ask: 'hide', page: page.url() });
      if (script) await page.evaluate(script);
    }
    await page.waitForTimeout(9000);
    if (blocking) {
      const names = await page.evaluate(await ask({ ask: 'collect' }));
      const script = await ask({ ask: 'generic', page: page.url(), names });
      if (script) await page.evaluate(script);
      await page.waitForTimeout(500);
    }
    result.final = page.url();
    result.title = await page.title();
    Object.assign(result, await page.evaluate(() => {
      const text = document.body ? document.body.innerText : '';
      const seen = (s) => [...document.querySelectorAll(s)].filter((e) => e.offsetWidth && e.offsetHeight).length;
      return {
        text: text.length, images: seen('img'), inputs: seen('input'), buttons: seen('button'),
        check: /captcha|are you (a )?(robot|human)|verify you are|unusual traffic|access denied|blocked by network security|drag the (puzzle|slider)/i.test(text),
      };
    }));
    await page.screenshot({ path: `${outDir}/${name}-${blocking ? 'blocked' : 'plain'}.png` });
  } catch (e) {
    result.failed = e.message.split('\n')[0];
  }
  result.total = total;
  await context.close();
  return result;
}

(async () => {
  fs.mkdirSync(outDir, { recursive: true });
  const proxy = process.env.HTTPS_PROXY;
  const browser = await chromium.launch(proxy ? { proxy: { server: proxy } } : {});
  const all = {};
  for (const name of only) {
    const runs = all[name] = [];
    for (const blocking of [false, true, true]) {
      const r = await load(browser, name, SITES[name], blocking);
      runs.push(r);
      console.log(`${name} ${blocking ? 'blocked' : 'plain  '} status=${r.status} stopped=${r.stopped.length}/${r.total}`
        + ` text=${r.text} img=${r.images} input=${r.inputs} button=${r.buttons} errors=${r.errors.length}`
        + (r.check ? ' BOT-CHECK' : '') + (r.failed ? ` FAILED ${r.failed}` : ''));
      // A site that asks whether we are a robot is not asked again.
      if (r.check) break;
    }
  }
  fs.writeFileSync(`${outDir}/report.json`, JSON.stringify(all, null, 1));
  await browser.close();
  engine.stdin.end();
})();

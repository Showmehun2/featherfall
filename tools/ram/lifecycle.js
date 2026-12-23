// What a browser gets back from tabs that are not looked at: hiding, freezing,
// telling Chromium memory is short, and discarding (closing the page and keeping
// only its address).
//
//   node tools/ram/lifecycle.js [--runs 3] [--block]
'use strict';
const { open, load, memory, filterProxy, blockedDomains, sleep, within, median } = require('./measure.js');

const STEPS = {
  freeze: async ({ sessions }) => {
    for (const s of sessions) await within(5000, s.send('Page.setWebLifecycleState', { state: 'frozen' }));
  },
  'memory-pressure': async ({ sessions }) => {
    for (const s of sessions) await within(5000, s.send('Memory.simulatePressureNotification', { level: 'critical' }));
  },
  discard: async ({ hidden }) => {
    for (const p of hidden) await p.close();
  },
};

async function main() {
  const at = process.argv.indexOf('--runs');
  const runs = at < 0 ? 3 : Number(process.argv[at + 1]);
  const proxy = await filterProxy(process.argv.includes('--block') ? await blockedDomains() : []);
  const results = {};
  for (let run = 0; run < runs; run++) {
    for (const [name, step] of Object.entries(STEPS)) {
      const b = await open([], proxy);
      const watchdog = setTimeout(() => { try { process.kill(-b.child.pid, 'SIGKILL'); } catch { /* gone */ } }, 240000);
      try {
        const { pages } = await load(b.context);
        // The last tab stays in front; the others are the hidden ones.
        const hidden = pages.slice(0, -1);
        const sessions = [];
        for (const p of hidden) sessions.push(await b.context.newCDPSession(p));
        for (const s of sessions) await s.send('Emulation.setFocusEmulationEnabled', { enabled: false });
        await sleep(15000);
        const before = memory(b.child.pid);
        await step({ sessions, hidden });
        await sleep(60000);
        const after = memory(b.child.pid);
        (results[name] ||= []).push({ before: before.total, after: after.total });
        console.log(run, name, Math.round(before.total), '->', Math.round(after.total));
      } catch (e) {
        console.log(run, name, 'run failed:', e.message.split('\n')[0]);
      }
      clearTimeout(watchdog);
      await b.close();
    }
  }
  proxy.close();
  console.log('\n| step on 5 hidden tabs (60 s after) | runs | median before MB | median after MB | median saved |\n|---|---|---|---|---|');
  for (const [name, r] of Object.entries(results)) {
    console.log(`| ${name} | ${r.length} | ${Math.round(median(r.map((x) => x.before)))} | ${Math.round(median(r.map((x) => x.after)))} | ${Math.round(median(r.map((x) => 100 * (1 - x.after / x.before))))}% |`);
  }
}

main().then(() => process.exit(0), (e) => { console.error(e); process.exit(1); });

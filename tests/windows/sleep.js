// Do unseen tabs of the downloadable program really stop? No debugger is attached: the pages
// call home once a second, and a suspended page cannot.
//   node tests/windows/sleep.js path\to\featherfall.exe
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { site } = require('./site');

const sleep = ms => new Promise(r => setTimeout(r, ms));
const { server, pings } = site();

server.listen(0, '127.0.0.1', async () => {
  const base = `http://127.0.0.1:${server.address().port}`;
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-sleep-'));
  const app = spawn(path.resolve(process.argv[2]), [1, 2, 3].map(id => `${base}/?id=${id}`), {
    env: { ...process.env, LOCALAPPDATA: data },
    stdio: 'inherit',
  });
  await sleep(50000);
  const before = { ...pings };
  await sleep(10000);
  const beats = [1, 2, 3].map(id => (pings[id] || 0) - (before[id] || 0));
  console.log(`calls home in 10 s (two unseen tabs, then the one shown): ${beats.join(' ')}`);
  execFileSync('powershell', ['-NoProfile', '-Command', `(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`]);
  await Promise.race([new Promise(r => app.on('exit', r)), sleep(15000)]);
  app.kill();
  server.close();
  const good = beats[0] <= 1 && beats[1] <= 1 && beats[2] >= 5;
  console.log(good ? 'PASS unseen tabs stop' : 'FAIL an unseen tab kept running, or the shown one stopped');
  process.exit(good ? 0 : 1);
});

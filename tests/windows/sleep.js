// Do unseen tabs of the downloadable program really stop? No debugger is attached: the pages
// call home once a second, and a suspended page cannot.
//   node tests/windows/sleep.js path\to\featherfall.exe
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { site } = require('./site');

const sleep = ms => new Promise(r => setTimeout(r, ms));
const { server, pings, shown } = site();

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
  // Minimized, the tab in front sleeps as well, and runs again when the window is back.
  const run = script => execFileSync('powershell', ['-NoProfile', '-Command', script]);
  // Taken while the window is up: minimized, it falls behind a hidden window the program also
  // has, which would then be taken for the main one.
  const handle = run(`(Get-Process -Id ${app.pid}).MainWindowHandle`).toString().trim();
  const show = how => run(`Add-Type -Namespace ff -Name win -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr h, int n);'
    [ff.win]::ShowWindowAsync([IntPtr]${handle}, ${how}) | Out-Null`);
  const count = async ms => { const was = pings[3] || 0; await sleep(ms); return (pings[3] || 0) - was; };
  show(6); // minimize
  await sleep(40000);
  const minimized = await count(10000);
  // Nothing else in front of it, or Windows would count it as hidden and slow it down.
  run('(New-Object -ComObject Shell.Application).MinimizeAll()');
  await sleep(1000);
  show(9); // restore
  await sleep(3000);
  const back = await count(10000);
  console.log(`the shown tab's calls home in 10 s: ${minimized} minimized, ${back} brought back (page ${shown[3]})`);
  run(`(Get-Process -Id ${app.pid}).CloseMainWindow() | Out-Null`);
  await Promise.race([new Promise(r => app.on('exit', r)), sleep(15000)]);
  app.kill();
  server.close();
  const good = beats[0] <= 1 && beats[1] <= 1 && beats[2] >= 5;
  console.log(good ? 'PASS unseen tabs stop' : 'FAIL an unseen tab kept running, or the shown one stopped');
  const rests = minimized <= 1 && back >= 5;
  console.log(rests ? 'PASS a minimized window rests and wakes' : 'FAIL a minimized window kept running, or did not wake');
  process.exit(good && rests ? 0 : 1);
});

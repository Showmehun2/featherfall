// Temporary: times a start with eight pages to restore.
const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { site } = require('./site');

const sleep = ms => new Promise(r => setTimeout(r, ms));
const ps = c => execFileSync('powershell', ['-NoProfile', '-Command', c]).toString().trim();
const { server, seen } = site();

async function run(exe, base, pages) {
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-start-'));
  const folder = path.join(data, 'Featherfall');
  fs.mkdirSync(folder);
  const tabs = [];
  for (let id = 1; id <= pages; id++) tabs.push(`${base}/?id=${id}`);
  fs.writeFileSync(path.join(folder, 'saved.json'), JSON.stringify({ settings: { restore_tabs: true }, shortcuts: [], tabs }));
  const one = async () => {
    seen.length = 0;
    // PowerShell starts it and watches for the window, printing the milliseconds.
    const script = `$s=[Diagnostics.Stopwatch]::StartNew(); $p=Start-Process '${exe}' -PassThru; while($p.MainWindowHandle -eq 0 -and $s.ElapsedMilliseconds -lt 20000){Start-Sleep -Milliseconds 10; $p.Refresh()}; "$($s.ElapsedMilliseconds) $($p.Id) $([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $s.ElapsedMilliseconds)"`;
    let first = 0;
    const watch = setInterval(() => { if (!first && seen.some(r => r.path === '/' && r.search === `?id=${pages}`)) first = Date.now(); }, 5);
    const child = spawn('powershell', ['-NoProfile', '-Command', script], { env: { ...process.env, LOCALAPPDATA: data }, stdio: ['ignore', 'pipe', 'inherit'] });
    let out = '';
    child.stdout.on('data', d => out += d);
    await sleep(20000);
    clearInterval(watch);
    const [shown, pid, began] = out.trim().split(/\s+/).map(Number);
    const loaded = new Set(seen.filter(r => r.path === '/').map(r => r.search)).size;
    const [mb, count] = ps("$m = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.Name -like '*featherfall*' -or $_.Name -like '*before*' -or $_.Name -like '*after*' -or $_.Name -like 'msedgewebview2*' }; \"$([math]::Round(($m | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB)) $(@($m).Count)\"").split(' ').map(Number);
    ps(`(Get-Process -Id ${pid}).CloseMainWindow() | Out-Null; Start-Sleep 5; Stop-Process -Id ${pid} -ErrorAction SilentlyContinue; exit 0`);
    await sleep(3000);
    return { shown, firstPage: first - began, loaded, mb, count };
  };
  return one;
}

server.listen(0, '127.0.0.1', async () => {
  const base = `http://127.0.0.1:${server.address().port}`;
  for (const pages of [1, 8]) {
    for (const name of ['before', 'after']) {
      const one = await run(path.resolve(`${name}.exe`), base, pages);
      await one(); // the first start makes the profile
      for (let i = 0; i < 3; i++) console.log(`${name} ${pages} tabs: ${JSON.stringify(await one())}`);
    }
  }
  server.close();
  process.exit(0);
});

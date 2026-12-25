// The local website the tests visit.
const http = require('http');

function site() {
  const seen = [];
  const pings = {};
  // Whether each page last said it was visible or hidden.
  const shown = {};
  // A page that asks for trackers, itself and from a frame of another origin, and calls home
  // once a second (so that a sleeping tab can be told from a waking one).
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    seen.push({ path: url.pathname, search: url.search, headers: req.headers });
    if (url.pathname === '/ping') {
      const id = url.searchParams.get('id');
      pings[id] = (pings[id] || 0) + 1;
      shown[id] = url.searchParams.get('v');
      return res.writeHead(204, { 'cache-control': 'no-store' }).end();
    }
    if (url.pathname.startsWith('/files/')) {
      const slow = url.pathname.endsWith('slow.txt');
      const part = Buffer.alloc(slow ? 65536 : 5, slow ? 'x' : 'hello');
      let left = slow ? 100 : 1;
      res.writeHead(200, { 'content-type': 'application/octet-stream', 'content-length': part.length * left,
        'content-disposition': `attachment; filename=ff-${url.pathname.slice(7)}` });
      const send = () => {
        if (res.destroyed) return;
        res.write(part);
        if (--left) setTimeout(send, 300); else res.end();
      };
      return send();
    }
    if (url.pathname.endsWith('.js')) {
      return res.writeHead(200, { 'content-type': 'text/javascript', 'cache-control': 'no-store' }).end('');
    }
    if (url.pathname === '/nothing') return res.writeHead(204).end();
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
    if (url.pathname === '/frame') return res.end('<script src="/ff-tracker.js?frame"></script>frame');
    if (url.pathname === '/opener') {
      return res.end(`<title>opener</title><script>window.got=[];addEventListener('message',e=>got.push(e.data));
window.open('/popup?unasked');</script>
<a id="nothing" href="#" onclick="window.open('/nothing');return false">nothing</a>
<button onclick="window.open('/popup','signin','width=400,height=500')">Sign in</button>
<a id="small" href="/files/small.txt">small</a> <a id="slow" href="/files/slow.txt">slow</a>`);
    }
    if (url.pathname === '/popup') {
      return res.end(`<title>popup</title>popup<script>setTimeout(()=>{opener&&opener.postMessage('signed in','*');
setTimeout(()=>window.close(),500)},2500)</script>`);
    }
    if (url.pathname === '/article') return res.end('<!doctype html><title>article</title><article><h1>A feather</h1>' + '<p>A feather falls slowly through the quiet air and lands.</p>'.repeat(8) + '</article><video></video>');
    if (url.pathname === '/form') return res.end('<!doctype html><title>form</title><input id="note">');
    if (url.pathname === '/plain') return res.end('<title>plain</title>plain');
    const id = (url.searchParams.get('id') || '0').replace(/\W/g, '');
    const other = `http://localhost:${server.address().port}`;
    res.end(`<!doctype html><title>Test ${id}</title><h1>Test page ${id}</h1>
<script>window.loaded={};
for (const [name, src] of [['own','/ff-tracker.js'],
    ['ga','https://www.google-analytics.com/analytics.js'],
    ['ads','https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js']]) {
  const s = document.createElement('script'); s.src = src;
  s.onload = () => loaded[name] = 'loaded'; s.onerror = () => loaded[name] = 'failed';
  document.head.append(s);
}
setInterval(() => fetch('/ping?id=${id}&v=' + document.visibilityState).catch(() => {}), 1000);</script>
<iframe src="${other}/frame"></iframe>`);
  });
  return { server, seen, pings, shown };
}

module.exports = { site };

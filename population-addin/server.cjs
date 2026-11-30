const https = require('node:https');
const fs = require('node:fs');
const path = require('node:path');
const certs = require('office-addin-dev-certs');
const root = path.join(__dirname, 'public');
const routes = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/index.html', ['index.html', 'text/html; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
  ['/population.js', ['population.js', 'text/javascript; charset=utf-8']],
  ['/gsap.min.js', ['gsap.min.js', 'text/javascript; charset=utf-8']],
  ['/icon.png', ['icon.png', 'image/png']],
  ['/kosis-source.txt', ['kosis-source.txt', 'text/plain; charset=utf-8']]
]);
(async () => {
  const options = await certs.getHttpsServerOptions();
  const server = https.createServer(options, (req, res) => {
    const route = routes.get(new URL(req.url, 'https://localhost:3443').pathname);
    if (!route || !['GET', 'HEAD'].includes(req.method)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'Content-Type':route[1], 'Cache-Control':'no-store', 'X-Content-Type-Options':'nosniff' });
    if(req.method === 'HEAD') return res.end();
    fs.createReadStream(path.join(root, route[0])).pipe(res);
  });
  server.on('error', error => { console.error(error.message); process.exitCode = 1; });
  server.listen(3443, '127.0.0.1', () => console.log('Population add-in: https://localhost:3443'));
})().catch(error => { console.error(error); process.exitCode = 1; });

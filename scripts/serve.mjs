import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';

const root = fileURLToPath(new URL('../web/', import.meta.url));
const mime = {'.json':'application/json','.bin':'application/octet-stream','.html':'text/html; charset=utf-8','.css':'text/css','.js':'text/javascript','.wasm':'application/wasm','.svg':'image/svg+xml','.jpg':'image/jpeg'};
export function serve() {
  return createServer(async (req, res) => {
    try {
      const pathname = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
      const file = resolve(root, '.' + (pathname === '/' ? '/index.html' : pathname));
      const type = mime[extname(file)];
      if (!file.startsWith(root) || !type || file.slice(root.length-1).includes(sep+'.')) throw Error();
      const body = await readFile(file);
      res.writeHead(200,{'Content-Type':type,'Cache-Control':'no-store'});
      res.end(body);
    } catch {
      res.writeHead(404); res.end('Not found');
    }
  });
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const server = serve();
  let port = Number(process.env.PORT || 4173);
  function listen() { server.listen(port,'127.0.0.1'); }
  server.on('error', err => {
    if (err.code==='EADDRINUSE' && port<65535) {port++;listen()}
    else throw err;
  });
  server.on('listening',()=>{
    const url = 'http://127.0.0.1:'+server.address().port+'/';
    console.log('Yatmaz Active Ragdoll   '+url+'   •   Ctrl+C to stop');
    if (!process.argv.includes('--no-open')) {
      spawn(process.platform==='darwin'?'open':'xdg-open',[url],{stdio:'ignore'})
        .on('error',()=>console.log('Open in a browser → '+url));
    }
  });
  listen();
}

// Draws the small pictures of the laboratory's list: web/lab/thumbs/*.jpg.
// Run it again when a motion has changed.   node scripts/thumbs.mjs [scenario-id …]
import {chromium} from 'playwright';
import {serve} from './serve.mjs';
import {once} from 'node:events';
import {mkdir} from 'node:fs/promises';
import {existsSync} from 'node:fs';
const only=process.argv.slice(2),out='web/lab/thumbs';
await mkdir(out,{recursive:true});
const server=serve().listen(0,'127.0.0.1');await once(server,'listening');
const browser=await chromium.launch({executablePath:process.env.CHROMIUM,channel:existsSync('/Applications/Google Chrome.app')?'chrome':undefined,args:['--enable-unsafe-swiftshader']});
try{
  // Drawn at twice the size of the list, so it stays sharp on a phone.
  const page=await browser.newPage({viewport:{width:336,height:216}});
  page.on('pageerror',e=>{throw e});
  await page.addInitScript(()=>addEventListener('DOMContentLoaded',()=>document.body.classList.add('bare','mute')));
  await page.route('**/fonts.g*/**',r=>r.abort());
  await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForFunction(()=>window.lab?.ready());
  const all=await page.evaluate(()=>lab.ALL.map(s=>[s.id,s.thumb]));
  for(const [id,second] of all.filter(([id,s])=>s!==undefined&&(!only.length||only.includes(id)))){
    // Two bodies are enough for a small picture.
    await page.evaluate(async([id,s])=>{const t=lab.ALL.find(s=>s.id===id);if(t.src==='live')t.bodies=t.bodies.slice(0,id.startsWith('children')?3:2);await lab.start(id);lab.stage.eye.zoom=lab.take.armed?.95:id.startsWith('children')?1.5:1.15;lab.at(s)},[id,second]);
    await page.screenshot({path:`${out}/${id}.jpg`,type:'jpeg',quality:78});
  }
  console.log('pictures are ready → '+out);
}finally{await browser.close();server.close()}

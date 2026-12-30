// Tries the laboratory: every scenario opens at the size of a computer and a phone, going back and
// pushing in the past leave the physics exact, and the buttons do what they say.
//   node scripts/check-page.mjs [target/laboratory]   the second form tries what scripts/bundle.mjs made
//   PART=deeds node scripts/check-page.mjs            only the buttons, or only wide or narrow
import {chromium} from 'playwright';
import {serve} from './serve.mjs';
import {createServer} from 'node:http';
import {once} from 'node:events';
import {mkdir,readFile} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import assert from 'node:assert/strict';
const folder=process.argv[2],out='captures/page';
await mkdir(out,{recursive:true});
const type={html:'text/html',js:'text/javascript',css:'text/css',json:'application/json',jpg:'image/jpeg'};
const server=(folder?createServer(async(q,r)=>{
  const name=q.url==='/'?'index.html':q.url.slice(1);
  try{const b=await readFile(folder+'/'+name);r.writeHead(200,{'Content-Type':type[name.split('.').pop()]});r.end(b)}catch{r.writeHead(404);r.end()}
}):serve()).listen(0,'127.0.0.1');
await once(server,'listening');
const site=`http://127.0.0.1:${server.address().port}/`,errors=[];
const browser=await chromium.launch({executablePath:process.env.CHROMIUM,channel:existsSync('/Applications/Google Chrome.app')?'chrome':undefined,args:['--enable-unsafe-swiftshader']});
const open=async(width,height)=>{
  const page=await browser.newPage({viewport:{width,height}});
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text()+' '+m.location().url)});
  await page.route('**/fonts.g*/**',r=>r.fulfill({contentType:'text/css',body:''}));
  await page.goto(site);await page.waitForFunction(()=>window.lab?.ready());return page;
};
// Every scenario at one size.
const walk=async(name,width,height)=>{
  const page=await open(width,height),ids=await page.evaluate(()=>lab.ALL.map(s=>[s.id,s.thumb??1]));
  for(const [id,second] of ids){
    await page.evaluate(async([id,s])=>{await lab.start(id);lab.at(s)},[id,second]);
    const seen=await page.evaluate(()=>({wide:document.documentElement.scrollWidth<=innerWidth,loading:document.querySelector('#loading').hidden,
      names:[...document.querySelectorAll('.who h2')].map(e=>e.textContent),film:document.querySelector('#acts').getBoundingClientRect().bottom,
      ink:(()=>{const c=document.querySelector('#stage'),t=document.createElement('canvas');t.width=60;t.height=40;const g=t.getContext('2d');g.drawImage(c,0,0,60,40);const d=g.getImageData(0,0,60,40).data;let n=0;for(let i=0;i<d.length;i+=4)if(Math.max(d[i],d[i+1],d[i+2])>120)n++;return n})()}));
    assert.ok(seen.wide,`${id} ${name} is too wide`);assert.ok(seen.loading,id);assert.ok(seen.names.every(Boolean),id);
    assert.ok(seen.ink>4,`${id} ${name}: the stage is empty`);
    if(width>1000)assert.ok(seen.film<=height,`${id}: the buttons are below the screen`);
    await page.screenshot({path:`${out}/${name}-${id}.jpg`,type:'jpeg',quality:75});
  }
  await page.close();return ids.length;
};
const deeds=async()=>{
  const page=await open(1280,820);
  // The list opens at the scenario on stage, and every heading opens and closes.
  const unfolded=()=>page.evaluate(()=>[...document.querySelectorAll('#groups details[open] h2')].map(h=>h.textContent));
  assert.deepEqual(await unfolded(),['Our picks']);
  await page.click('#groups summary:has-text("Walking")');await page.click('#groups summary:has-text("Our picks")');
  assert.deepEqual(await unfolded(),['Walking']);
  assert.equal(await page.evaluate(()=>document.querySelectorAll('#groups section:first-child a').length),10);
  await page.click('#groups a[href="#walking"]');await page.waitForFunction(()=>location.hash==='#walking'&&lab.ready());
  assert.equal(await page.evaluate(()=>[...document.querySelectorAll('.sign')].every(s=>s.children.length>0)),true);
  // Going back and doing the same again gives the very same bodies; going back alone changes nothing.
  const result=await page.evaluate(async()=>{
    const pose=i=>Array.from(lab.take.tracks[0].poses[i]).join();
    await lab.start('getup');lab.at(6);const whole=pose(300),n=lab.take.length;
    lab.at(2);const same=pose(300)===whole&&lab.take.length===n;
    lab.act({type:'push',angle:90,power:120});lab.at(5);const other=pose(300);
    lab.at(2);lab.act({type:'push',angle:90,power:120});lab.at(5);const again=pose(300);
    await lab.start('touch');lab.at(0);await lab.start('getup');
    return {same,changed:other!==whole,repeats:other===again};
  });
  assert.deepEqual(result,{same:true,changed:true,repeats:true});
  // A scenario ends, offers slow motion and the next one.
  await page.evaluate(async()=>{await lab.start('catch');lab.seek(lab.take.end-3)});
  await page.click('#play');await page.waitForSelector('#after:not([hidden])');
  await page.click('#slowly');await page.waitForSelector('#speed [value="0.25"][aria-pressed=true]');
  await page.evaluate(()=>lab.seek(lab.take.end-2));await page.click('#play');await page.click('#following');
  await page.waitForFunction(()=>location.hash==='#feet-together'&&lab.ready());
  // The timeline goes anywhere, also ahead of the physics.
  await page.evaluate(()=>lab.start('pole'));
  const b=await page.locator('#track').boundingBox();await page.mouse.click(b.x+b.width*.5,b.y+8);
  await page.waitForFunction(()=>Math.abs(lab.pos-lab.take.end/2)<6,null,{timeout:20000});
  // The panel for changes and pushing in the past.
  await page.click('#change');await page.selectOption('#who0','1');
  await page.waitForFunction(()=>lab.ready()&&lab.take.tracks[0].name==='Old');
  await page.click('#addBody').catch(()=>{});
  await page.waitForFunction(()=>lab.ready()&&lab.take.length>40);
  await page.click('#more');assert.equal(await page.evaluate(()=>lab.take.events.at(-1).type),'push');
  // Touching the body on the bench pushes it there.
  await page.evaluate(async()=>{await lab.start('touch');lab.at(.2)});
  const s=await page.locator('#stage').boundingBox();await page.mouse.click(s.x+s.width/2,s.y+s.height*.42);
  assert.equal(await page.evaluate(()=>lab.take.events.at(-1)?.type),'touch');
  // A blow lands where it is chosen and where the body is touched, from the side it is set to.
  await page.evaluate(async()=>{await lab.start('strike');lab.at(-.2)});
  await page.selectOption('#spot','head');await page.click('#more');
  assert.deepEqual(await page.evaluate(()=>lab.take.events.filter(e=>!e.plan).map(e=>[e.type,e.part,e.angle])),[['blow',3,45]]);
  await page.evaluate(async()=>{await lab.start('knees');await lab.start('strike');lab.at(-.2)});
  await page.mouse.click(s.x+s.width/2,s.y+s.height*.42);
  const touched=await page.evaluate(()=>{const e=lab.take.events.findLast(e=>!e.plan);lab.at(0);return e&&[e.type,e.place,e.given>0,e.hit.length]});
  assert.deepEqual(touched,['blow',null,true,3]);
  // A weapon strikes where the body is touched, leaves its harm there, and that heals.
  await page.evaluate(async()=>{await lab.start('weapons');lab.at(.1)});
  await page.click('.arms button:text-is("Knife")');
  const w=await page.locator('#stage').boundingBox();await page.mouse.click(w.x+w.width/2,w.y+w.height*.42);
  const struck=await page.evaluate(()=>{lab.at(3);const all=lab.take.events.filter(e=>e.type==='weapon'),e=all[0],h=lab.take.tracks[0].extra.at(-1).health;
    return [all.length,e.weapon,e.harm>.4,h[e.met]===Math.fround(e.harm),e.wait===e.t-e.from]});
  assert.deepEqual(struck,[1,7,true,true,true]);
  await page.click('#heal');assert.deepEqual(await page.evaluate(()=>{lab.at(4);const h=lab.take.tracks[0].extra.at(-1).health;return [Math.max(...h.slice(0,20)),h[21],h[22],h[23],h[24]]}),[0,0,1,1,0]);
  // Another body in the same place: fat keeps part of the knife out.
  const cut=[];for(const who of ['0','6']){await page.evaluate(()=>lab.start('knife-belly'));await page.selectOption('#whom',who);await page.waitForFunction(()=>lab.take);
    cut.push(await page.evaluate(()=>{lab.at(3);return [document.querySelector('#whom').selectedOptions[0].text,lab.take.events.find(e=>e.type==='weapon').harm]}))}
  assert(cut[0][0]==='Normal'&&cut[1][0]==='180 kg fat'&&cut[1][1]<.8*cut[0][1],String(cut));
  // A stopped heart leaves some seconds, and blood runs as fast as one asks.
  const heart=await page.evaluate(async()=>{await lab.start('heart');lab.at(2.5);const h=()=>lab.take.tracks[0].extra.at(-1),early=h().health[22];lab.at(13);return [early>.9,h().health[22],(h().health[24]&4)>0]});
  assert.deepEqual(heart,[true,0,true]);
  await page.evaluate(()=>lab.start('carotid'));
  const blood=[];for(const k of ['1','10']){await page.evaluate(()=>lab.at(0));await page.selectOption('#bleeds',k);blood.push(await page.evaluate(()=>{lab.at(6);return lab.take.tracks[0].extra.at(-1).health[17]}))}
  assert(blood[1]>4*blood[0]&&blood[0]>.01,String(blood));
  // Fire repeats, burns whoever runs more than whoever rolls, and water ends it.
  const fire=await page.evaluate(async()=>{
    await lab.start('run-or-roll');lab.at(14);const f=()=>lab.take.tracks.map(t=>t.extra.at(-1).fire),[runs,rolls]=f(),first=runs.join();
    lab.at(1);lab.at(14);const out={again:f()[0].join()===first,more:runs[129]>2*rolls[129],out:rolls[128]<.01,turns:rolls[131]>1};
    lab.at(3);lab.act({type:'douse'});lab.at(4);return {...out,water:Math.max(...f()[0].slice(0,64))};
  });
  assert.deepEqual(fire,{again:true,more:true,out:true,turns:true,water:0});
  // Chosen with the buttons: where it starts and that it rolls. A touch sets that place alight too.
  await page.evaluate(()=>lab.start('fire'));await page.click('.armed button:text-is("Right sleeve")');await page.waitForFunction(()=>lab.take);
  await page.click('.armed button:text-is("Lies down and rolls")');await page.waitForFunction(()=>lab.take);
  await page.evaluate(()=>lab.at(1));const flame=await page.locator('#stage').boundingBox();await page.mouse.click(flame.x+flame.width/2,flame.y+flame.height*.42);
  assert.deepEqual(await page.evaluate(()=>{const e=lab.take.events;return [e[0].part,e.length,e.at(-1).type,lab.now.reacts]}),[8,2,'ignite','roll']);
  // Everybody in a crowd repeats too, and pushing in the past leaves the rest of the plan alone.
  const crowd=await page.evaluate(async()=>{
    const poses=i=>lab.take.tracks.map(t=>Array.from(t.poses[i]).join()).join('|');
    await lab.start('pile');lab.at(4);const whole=poses(260);
    lab.at(.1);lab.at(4);const same=poses(260)===whole;
    lab.at(.1);lab.act({type:'push',id:0,angle:90,power:80});const plan=lab.take.events.filter(e=>e.plan).length;lab.at(4);
    return {same,changed:poses(260)!==whole,plan,met:lab.take.tracks[0].down.some(Boolean)};
  });
  assert.deepEqual(crowd,{same:true,changed:true,plan:2,met:true});
  // Started without its action nothing happens until somebody asks for it.
  await page.evaluate(()=>lab.start('getup'));await page.click('#calm');await page.waitForFunction(()=>lab.take);
  assert.deepEqual(await page.evaluate(()=>{lab.at(2);return [lab.take.events.length,lab.take.tracks.some(t=>t.down.some(Boolean))]}),[0,false]);
  await page.click('#more');assert.equal(await page.evaluate(()=>{lab.at(4);return lab.take.tracks.every(t=>t.down.some(Boolean))}),true);
  // Only one falls onto the one who lies there already.
  assert.deepEqual(await page.evaluate(async()=>{await lab.start('under-180');return lab.take.events.map(e=>[e.type,e.id])}),[['push',0],['wake',1]]);
  // A hand on the rail helps up.
  const rail=await page.evaluate(async()=>{await lab.start('rise-rail');lab.at(8);const t=lab.take.tracks[0];return [t.states.some(s=>s[0]==='Holding on'),t.down.at(-1)]});
  assert.equal(rail[0],true);assert(!rail[1]);
  // Bodies of children only get up and walk: no push, no weapon, no fire, no bodies to add.
  for(const id of ['children-rise','children-walking']){
    await page.evaluate(id=>lab.start(id),id);
    assert.deepEqual(await page.evaluate(()=>[lab.take.events.some(e=>!['rise','walk'].includes(e.type)),!!document.querySelector('.armed,.arms,#spot')]),[false,false],id);
  }
  // The empty stage: every tool does its deed where one touches, and nothing before that.
  await page.evaluate(async()=>{await lab.start('build');lab.at(.5)});
  assert.deepEqual(await page.evaluate(()=>lab.take.events),[]);
  assert.equal(await page.evaluate(()=>[...document.querySelectorAll('.panel option,aside option')].some(o=>/years|child/i.test(o.text))),false);
  const tap=async()=>{const s=await page.locator('#stage').boundingBox();await page.mouse.click(s.x+s.width/2,s.y+s.height*.5);return page.evaluate(()=>lab.take.events.at(-1)?.type)};
  const built=[];for(const tool of ['Push or strike','Shoot or stab','Set on fire','Walk']){
    await page.evaluate(async()=>{await lab.start('getup');await lab.start('build');lab.at(.5)});
    await page.click(`#acts button:text-is("${tool}")`);built.push(await tap());
  }
  assert.deepEqual(built,['blow','weapon','ignite','walk']);
  // Whoever holds a gun shoots by himself, the same way every time, and a touch aims him anew.
  const held=await page.evaluate(async()=>{
    await lab.start('armed');lab.at(3);const first=JSON.stringify(lab.take.hits);
    lab.at(.1);lab.at(3);const again=JSON.stringify(lab.take.hits)===first,[h]=lab.take.hits;
    lab.act({type:'aim',id:0,who:1,part:10},{type:'shoot',id:0,wait:3});lab.at(5);
    return {again,by:h.by,id:h.id,met:h.met,shots:lab.take.hits.length,gun:lab.take.tracks[0].extra.at(-1).held[0],bare:!lab.take.tracks[1].extra.at(-1).held};
  });
  assert.deepEqual(held,{again:true,by:0,id:1,met:2,shots:2,gun:1,bare:true});
  await page.close();
};
try{
  const parts={wide:()=>walk('wide',1440,860),narrow:()=>walk('narrow',390,844),deeds};
  const chosen=process.env.PART?[process.env.PART]:Object.keys(parts);
  const [total]=await Promise.all(chosen.map(name=>parts[name]()));
  assert.deepEqual(errors,[]);
  console.log(`Laboratory · ${chosen.join(', ')} checked${total?`, ${total} scenarios`:''} → ${out}`);
}finally{await browser.close();server.close()}

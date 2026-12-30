// The table in README.md: thrown down from 24 sides with two strengths on every ground, who gets up
// within 20 seconds and then stands for three? Takes some minutes. Run ./run.sh --build first.
//   node scripts/network-table.mjs                    written by hand and the network in web/
//   node scripts/network-table.mjs OTHER.bin          that network next to the one in web/
//   node scripts/network-table.mjs OTHER.bin 7        other falls, chosen by the number
//   WHO=1 …                                           another body, as WHO in web/lab/scenarios.js counts
import {readFile} from 'node:fs/promises';
import {availableParallelism} from 'node:os';
import {Worker,isMainThread,parentPort,workerData} from 'node:worker_threads';
const web=new URL('../web/',import.meta.url),FRAME=120,GROUNDS={flat:0,snow:1,mud:3,sand:4,water:5,ice:6};
if(isMainThread){
  const [other,number='0']=process.argv.slice(2),who=Number(process.env.WHO||0);
  if(!(who>=0&&who<7))throw Error('WHO is a number from 0 to 6: nobody throws children down');
  // Number 0 are the falls of the README. Every other one shifts sides and strengths by its own chance.
  let state=Number(number)*2654435761>>>0;
  const chance=()=>{if(!Number(number))return 0;state=state+0x6D2B79F5>>>0;let t=Math.imul(state^state>>>15,1|state);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296-.5};
  const files=other?[new URL('getup-net.bin',web).pathname,other]:[new URL('getup-net.bin',web).pathname];
  const runs=other?[['in web/',2,0],['other',2,1]]:[['by hand',1,0],['network',2,0]],jobs=[];
  for(const [name,ground] of Object.entries(GROUNDS))for(let k=0;k<24;k++)for(const strength of [140,165]){
    const angle=k*15+chance()*15,push=strength+chance()*20;
    for(const [run,way,file] of runs)jobs.push({name,ground,who,run,way,file,angle,push});
  }
  const done=[],left=[...jobs];
  await Promise.all(Array.from({length:Math.min(availableParallelism(),12)},()=>new Promise((end,fail)=>{
    const w=new Worker(new URL(import.meta.url),{workerData:files}),next=()=>{const j=left.shift();if(j)w.postMessage(j);else w.terminate().then(end)};
    w.on('message',r=>{done.push(r);next()});w.on('error',fail);next();
  })));
  const middle=a=>a.sort((x,y)=>x-y)[a.length>>1];
  for(const name of Object.keys(GROUNDS))console.log(name.padEnd(6),runs.map(([run])=>{
    const all=done.filter(r=>r.name===name&&r.run===run&&r.fell),up=all.filter(r=>r.stood);
    return `${run} ${String(up.length).padStart(2)} of ${all.length}, half of them within ${(middle(up.map(r=>r.seconds))??0).toFixed(1)} s`;
  }).join('   '));
}else{
  const module=await WebAssembly.compile(await readFile(new URL('yatmaz.wasm',web))),nets=await Promise.all(workerData.map(f=>readFile(f)));
  parentPort.on('message',async j=>{
    const c=(await WebAssembly.instantiate(module,{})).exports,net=nets[j.file];
    new Uint8Array(c.memory.buffer,c.cast_net_file(),net.length).set(net);
    if(!c.cast_net_load(net.length))throw Error('This is not a network that fits');
    c.crowd_add(j.who,j.way,false,0,0,0);c.crowd_reset(1);if(j.ground)c.crowd_ground(j.ground);
    c.crowd_step(60);c.crowd_push(0,j.angle,j.push);
    let on=0,r={...j,fell:false,stood:false,seconds:0};
    for(let t=1;t<=200&&!r.stood;t++){
      c.crowd_step(12);
      const s=new Float32Array(c.memory.buffer,c.crowd_frame(),FRAME)[1];
      r.fell||=s===2;on=r.fell&&s<2?on+1:0;r.stood=on>=30;r.seconds=t/10-3;
    }
    parentPort.postMessage(r);
  });
}

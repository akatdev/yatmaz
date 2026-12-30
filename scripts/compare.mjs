// Do two builds give exactly the same motion in the same trials? Without and with the network, and walking.
//   cp web/yatmaz.wasm /tmp/old.wasm; (change) ./run.sh --build; node scripts/compare.mjs /tmp/old.wasm
import {readFile} from 'node:fs/promises';
import {availableParallelism} from 'node:os';
import {Worker,isMainThread,parentPort} from 'node:worker_threads';
const [before,after='web/yatmaz.wasm']=process.argv.slice(2);
if(!before){console.error('Usage: node scripts/compare.mjs old.wasm [new.wasm]');process.exit(2)}
const PEOPLE=[['normal',0],['old',1],['drunk',2],['110 kg muscular',4],['110 kg fat',5],['180 kg fat',6]];
const GROUPS={
  'without network':[
    ...PEOPLE.map(([name,who])=>({name,who,way:1,from:225,push:110})),
    ...['normal','old','drunk'].map((name,who)=>({name:name+', balanced stance',who,way:3,from:225,push:110})),
    ...['snow','deep snow','mud','sand','water','ice'].map((name,i)=>({name,ground:i+1,from:180,push:110})),
    ...['side rail','front rail','pole'].map((name,i)=>({name,bar:i+1,from:90,push:80})),
  ],
  'with network':[0,225].flatMap(from=>[
    ...PEOPLE.map(([name,who])=>({name:`${name}, ${from}°`,who,way:2,from,push:150})),
    ...[['snow',1],['mud',3],['sand',4],['water',5]].map(([name,ground])=>({name:`${name}, ${from}°`,ground,way:2,from,push:150})),
  ]),
  'walking':PEOPLE.flatMap(([name,who])=>[[0,.8],[90,1.3],[180,.5,30]].map(([to,speed,push])=>
    ({name:`${name}, ${speed} m/s${push?', pushed':''}`,who,way:3,walk:[to,speed],from:90,push,at:600}))),
};
const net=await readFile(new URL('../web/getup-net.bin',import.meta.url)).catch(()=>null);
if(!net){if(isMainThread)console.log('web/getup-net.bin is missing, not tried with the network\n');delete GROUPS['with network']}
// Once per file: compiled anew for every trial, it never gets to the fast code.
const modules=Object.fromEntries(await Promise.all([before,after].map(async f=>[f,await WebAssembly.compile(await readFile(f))])));
async function run(file,{who=0,way=1,ground=0,bar=0,walk,from,push,at=0}){
  const c=(await WebAssembly.instantiate(modules[file],{})).exports,out=[];
  if(way===2){
    new Uint8Array(c.memory.buffer,c.cast_net_file(),net.length).set(net);
    if(!c.cast_net_load(net.length))throw Error(file+' could not read the network');
  }
  c.cast_role(0,who,way);c.cast_ground(0,ground);c.cast_bar(bar);c.cast_reset(1);c.cast_step(60);
  if(walk)c.cast_walk(...walk);
  for(let t=0;t<1500;t+=10){if(push&&t===at)c.cast_push(from,push);c.cast_step(10);out.push([...new Uint32Array(c.memory.buffer,c.cast_frame(),120)])}
  return out;
}
if(!isMainThread)parentPort.on('message',async trial=>{
  const a=await run(before,trial),b=await run(after,trial);
  parentPort.postMessage(a.findIndex((row,i)=>row.some((v,j)=>v!==b[i][j])));
});
else{
  const jobs=Object.entries(GROUPS).flatMap(([group,trials])=>trials.map(trial=>({group,trial}))),wait=[...jobs];
  // At most two on a Mac, to keep it quiet.
  await Promise.all(Array.from({length:Math.min(availableParallelism(),process.platform==='darwin'?2:4)},()=>new Promise((done,fail)=>{
    const w=new Worker(new URL(import.meta.url),{argv:process.argv.slice(2)});let job;
    const next=()=>{job=wait.shift();if(job)w.postMessage(job.trial);else{w.terminate();done()}};
    w.on('message',k=>{job.k=k;next()});w.on('error',fail);next();
  })));
  for(const group of Object.keys(GROUPS)){
    const all=jobs.filter(j=>j.group===group),differ=all.filter(j=>j.k>=0);
    for(const {trial,k} of differ)console.log(`  ${group} · ${trial.name}: ${((k+1)*10/120).toFixed(2)} s until they part`);
    console.log(`${group}: ${all.length-differ.length}/${all.length} exactly the same`);
    if(differ.length)process.exitCode=1;
  }
}

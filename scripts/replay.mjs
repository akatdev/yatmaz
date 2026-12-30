// The physics in Node, without a page. The same input must give the same bytes, tick for tick.
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const web=new URL('../web/',import.meta.url),FRAME=120,RISING=3;
const module=await WebAssembly.compile(await readFile(new URL('yatmaz.wasm',web))),net=await readFile(new URL('getup-net.bin',web));
assert.deepEqual(WebAssembly.Module.imports(module),[]);
const make=async()=>{
  const e=(await WebAssembly.instantiate(module,{})).exports;
  new Uint8Array(e.memory.buffer,e.cast_net_file(),net.length).set(net);
  assert.equal(e.cast_net_load(net.length),1);
  return e;
};
const frame=(e,people)=>new Float32Array(e.memory.buffer,e.crowd_frame(),FRAME*people);
// A push, a walk, a weapon, fire and another push among three bodies.
const plan={0:e=>e.crowd_push(0,180,165),200:e=>e.crowd_walk(2,90,1.1),700:e=>e.crowd_push(1,90,140),1000:e=>e.crowd_ignite(2,1)};
const run=(e,angle)=>{
  [0,1,6].forEach((who,i)=>e.crowd_add(who,2,true,-.8*i,0,0));
  e.crowd_reset(1);
  const seen=[];
  for(let tick=0;tick<1800;tick+=4){
    if(tick===0&&angle!==undefined)e.crowd_push(0,angle,165);else plan[tick]?.(e);
    e.crowd_step(4);
    const f=frame(e,3).slice();
    assert.ok(f.every(Number.isFinite),`Not a number at ${tick}`);
    seen.push(f);
  }
  return seen;
};
const same=(a,b)=>a.every((f,i)=>Buffer.from(f.buffer).equals(Buffer.from(b[i].buffer)));
const [a,b]=[await make(),await make()],first=run(a);
assert.ok(same(first,run(b)),'Two fresh starts differ');
assert.ok(same(first,run(a)),'A second run in the same instance differs');
assert.ok(!same(first,run(b,90)),'Another push changes nothing');
// From all sides: falls, gets up by itself with the network and stands on its feet again.
const up=[0,90,180,270].map(angle=>{
  a.crowd_add(0,2,true,0,0,0);a.crowd_reset(1);a.crowd_step(60);a.crowd_push(0,angle,165);
  let rose=false;
  for(let k=0;k<150;k++){a.crowd_step(12);rose||=frame(a,1)[1]===RISING}
  assert.ok(rose,`Pushed at ${angle} it never tried to get up`);
  return frame(a,1)[1]<2;
}).filter(Boolean).length;
assert.ok(up>=3,`Only ${up} of 4 stand again`);
console.log(`WASM · three runs match byte for byte, another push differs, ${up} of 4 falls end on the feet.`);

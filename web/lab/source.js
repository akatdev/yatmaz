// Where the bodies on the stage come from: the live physics or the
// live joint bench. Each gives the same thing, a take: tracks with one pose per 1/60 s. So one
// player shows them all and can go back in time in every one. No physics here.
import {GROUNDS} from '../grounds.js';
import {WHO,NET,LIKE,HAND,SPOTS,VITALS,BLOWS,WEAPONS,FIRES,reach} from './scenarios.js';
import {LEAD} from './weapons.js';

export const RATE=60,N=16;
const HZ=120,SIZE=N*7,HEAD=8,FRAME=HEAD+SIZE;
// Harm of every part, then the pain, the blood lost, how each leg limps, all of the blood in ml,
// ml that run out in a second, how awake it is, the oxygen left and a bit for every organ hit.
const HEALTH=N+9;
// The weapon in the hand, as `crowd_wielded` counts it.
const WIELDED=24;
// Half a second of standing before anything happens.
const WAIT=30;
// Flames and heat on every side of every part and five more, as `crowd_burns` counts them.
const BURNS=N*8+5;
export const INKS=['#a6e26a','#c9a2ff','#ffa94d','#ff8fb8','#8fa8ff'];
export const STATE={stand:['Standing','#4c5a6b'],step:['Stepping','#e8d44d'],guard:['Bracing','#5ad1c8'],losing:['Lost its balance','#ff6b5e'],
  down:['Down','#8a7bd8'],rise:['Getting up','#7fe08a'],out:['Unconscious','#39424f'],grip:['Holding on','#f58fd0'],swim:['Swimming','#5fa8ff'],
  walk:['Walking','#cfe0f5'],rest:['Down, out of breath, resting','#6a5aa8'],fell:['Fell','#ff6b5e'],dead:['Dead','#2b313a']};
const S=STATE;
const CHOICE=[S.stand,S.step,S.guard,S.losing,S.down,S.rise,S.out,S.grip,S.swim,S.walk];
// The states of the core itself, on the bench.
const PLAIN=[S.stand,S.step,S.fell,S.rise,S.out,S.dead];

let core,trained=false;
export async function open({load,network}){
  core=await load();
  const file=await network();
  if(file?.length<=core.cast_net_size()){
    new Uint8Array(core.memory.buffer,core.cast_net_file(),file.length).set(file);
    trained=!!core.cast_net_load(file.length);
  }
  return trained;
}
const floats=(ptr,n)=>new Float32Array(core.memory.buffer,ptr,n);

// A drawn body is used again for the next scenario, so everybody says how it is built.
const USUAL=Array.from({length:N},()=>[1,1,1,0,0,0]);
function track(rest){
  // `at` is where the camera looks: it walks along, but not with every sway.
  return {scale:1,room:USUAL,poses:[],states:[],centers:[],at:[],down:[],...rest};
}
function add(t,pose,center,state,down){
  t.poses.push(pose);t.centers.push(center);t.states.push(state);t.down.push(down);
  const last=t.at.at(-1);
  if(!last){t.at.push([center[0],center[2],center[1]]);return}
  const dx=center[0]-last[0],dz=center[2]-last[1],far=Math.hypot(dx,dz),part=.12*Math.max(0,1-.15/(far||1));
  t.at.push([last[0]+dx*part,last[1]+dz*part,last[2]+(center[1]-last[2])*.03]);
}
const cut=(t,n)=>{for(const k of ['poses','states','centers','at','down','extra','prints'])if(t[k])t[k].length=Math.min(t[k].length,n)};

// What the live physics and the bench share. `events` is what was done and when, `length`
// how far it has been worked out. Doing something in the past forgets what came after.
class Live{
  live=true;before=WAIT;events=[];saved=[];
  get length(){return this.tracks[0].poses.length}
  // Works out one more frame.
  more(){
    const n=this.length;
    // The whole memory of the physics, so going back is exact and quick.
    if((n-1)%120===0&&this.saved.length<=(n-1)/120)this.saved.push(new Uint8Array(core.memory.buffer).slice());
    for(const e of this.events)if(e.t===n-1)this.apply(e);
    this.step();this.record();
  }
  back(i){
    if(i>=this.length-1)return;
    const k=Math.min(this.saved.length-1,Math.floor(i/120));
    new Uint8Array(core.memory.buffer).set(this.saved[k]);
    if(this.hits)this.hits=this.hits.filter(h=>h.t<=k*120);
    this.saved.length=k+1;this.tracks.forEach(t=>cut(t,k*120+1));
    while(this.length<=i)this.more();
  }
  // From frame `i` on, forgetting whatever was to come but what the scenario had planned.
  act(i,...events){
    // A weapon that is already on its way still strikes, a planned one makes way for a new one.
    this.events=this.events.filter(e=>e.t<i||e.from<i||e.plan&&!(['weapon','shoot'].includes(e.type)&&events.at(-1).type===e.type));
    this.back(i);
    this.events.push(...events.map(e=>({...e,from:i,t:i+(e.wait||0)})));
    this.end=Math.max(this.end,i+RATE*(events[0].type==='walk'&&events[0].power?20:10));
  }
}

// One more frame of a body as the live physics tells it, from place `o` on.
function tell(t,f,o){
  const choice=f[o];
  // Out of breath on the floor: it rests and will try again.
  add(t,f.subarray(o+HEAD,o+FRAME),[f[o+4],f[o+5],f[o+6]],f[o+7]===4&&choice===4?S.rest:choice===6&&f[o+1]===2?S.down:choice===6&&f[o+1]===5?S.dead:CHOICE[choice],f[o+1]>1&&choice!==8);
  t.extra.push({steps:f[o+2],reason:f[o+7],choice});
}
const same=(list,f)=>list.every(x=>f(x)===f(list[0]));
// Named by what sets them apart.
function names(bodies){
  if(bodies.length>1&&same(bodies,b=>b.who)){
    if(!same(bodies,b=>b.ground))return bodies.map(b=>GROUNDS[b.ground][0]);
    if(!same(bodies,b=>b.catches))return bodies.map(b=>b.catches?'Catches itself':'Does not');
    if(!same(bodies,b=>b.way))return bodies.some(b=>b.way===HAND)&&!bodies.some(b=>b.way===NET)?
      bodies.map(b=>b.way===LIKE?'Balanced stance':'Without'):bodies.map(b=>b.way===NET?'Neural network':'Hand-written');
  }
  return bodies.map(b=>WHO[b.who]);
}
export class Cast extends Live{
  constructor(s){
    super();
    const walks=s.how==='walk';
    this.setup=s;this.end=s.seconds*RATE;
    const bodies=s.bodies.map(b=>({...b,ground:walks?0:b.ground}));
    // The core always moves three bodies. A slot nobody sees copies the first.
    for(let i=0;i<3;i++){
      const b=bodies[i]||bodies[0];
      core.cast_role(i,b.who,b.way);core.cast_ground(i,b.ground);core.cast_catch(i,b.catches);
    }
    core.cast_hall(walks);core.cast_bar(walks?0:s.bar);core.cast_bag(s.bag);core.cast_reset(s.seed||1);if(s.how==='rise')core.cast_lay();
    const room=floats(core.cast_room(),3*N*6).slice(),long=floats(core.cast_long(),3*N).slice(),size=floats(core.cast_size(),3).slice();
    const ends=floats(core.cast_ends(),18).slice(),layers=floats(core.cast_layers(),GROUNDS.length*2).slice(),table=floats(core.cast_table(),88).slice();
    const name=names(bodies);
    this.tracks=bodies.map((b,i)=>track({name:name[i],ink:INKS[i],scale:size[i],extra:[],prints:[],body:b,
      traits:table.slice(b.who*8,b.who*8+8),long:long.slice(i*N,i*N+N),
      room:Array.from({length:N},(_,k)=>Array.from(room.subarray((i*N+k)*6,(i*N+k+1)*6))),
      ground:b.ground,layer:layers.slice(b.ground*2,b.ground*2+2),bar:!walks&&s.bar?[ends.slice(i*6,i*6+3),ends.slice(i*6+3,i*6+6)]:null}));
    this.record();
    this.events=s.calm?[]:[{type:s.how,angle:s.angle,power:s.power,t:WAIT}];
  }
  apply({type,angle,power}){
    if(type==='push')core.cast_push(angle,power);
    else if(type==='brake')core.cast_brake(angle,power);
    else if(type==='walk')core.cast_walk(angle,power);
    else if(type==='bag')core.cast_bag(power);
    else if(type==='rise')core.cast_wake();
  }
  step(){core.cast_step(HZ/RATE)}
  record(){
    const f=floats(core.cast_frame(),FRAME*3).slice();
    this.tracks.forEach((t,i)=>{
      tell(t,f,i*FRAME);
      if(this.setup.how==='rise'&&!this.events.some(e=>e.type==='rise'&&e.t<this.length))t.states[t.states.length-1]=S.down;
      if(t.layer[1]<0){
        const p=floats(core.cast_prints(i),N*9*5);let n=0;while(p[n+3]>0)n+=5;
        t.prints.push(p.slice(0,n+5));
      }
    });
  }
  // What was asked last before frame `i`: a push, a brake, a walk.
  last(i,type){return this.events.findLast(e=>e.t<=i&&(!type||e.type===type))}
  walking(i){const e=this.last(i,'walk');return e?.power?e:null}
  bag(i){return this.last(i,'bag')?.power??this.setup.bag}
}

// What the chosen place, way and strength make of a blow: one, or one on each knee.
export const blows=s=>(Array.isArray(s.place)?s.place:SPOTS[s.place][1]).map(([part,at,id=0])=>
  ({type:'blow',id,part,at,angle:s.angle,power:s.power,seconds:BLOWS[s.blow][1],place:Array.isArray(s.place)?null:s.place}));
// A weapon goes beside the vital places unless it is sent there.
const aim=place=>VITALS[place]?.[1]||SPOTS[place][2]||SPOTS[place][1][0];
// The same for a weapon. `look` is how somebody saw the place they touched.
export const strikes=s=>(Array.isArray(s.place)?s.place:(s.each||[[0]]).map(([id])=>[...aim(s.place),id])).map(([part,at,id=0,look])=>{
  const weapon=s.each?.find(k=>k[0]===id)?.[1]??s.weapon;
  return {type:'weapon',id,part,at,look,angle:s.angle,weapon,power:WEAPONS[weapon][2]?1:s.power,place:Array.isArray(s.place)?null:s.place,wait:Math.round(LEAD*RATE)};
});
// Where the clothes catch fire, on everybody who is to burn.
export const lights=s=>(Array.isArray(s.place)?s.place:s.bodies.map((_,id)=>[FIRES[s.place][1],id])).map(([part,id])=>({type:'ignite',id,part}));
// Everybody in one world, so they run into each other.
export class Crowd extends Live{
  together=true;
  constructor(s){
    super();
    this.setup=s;this.end=s.seconds*RATE;const free=s.how==='free';this.held=free||s.how==='hold';this.armed=this.held||s.how==='weapon';this.hits=[];this.fiery=free||s.how==='burn';
    s.bodies.forEach((b,i)=>core.crowd_add(b.who,b.way,b.catches,...s.how==='hold'&&!s.brings&&i?[reach(s.weapon),0]:b.at,b.turned||0));
    core.crowd_reset(s.seed||1);if(this.armed)core.crowd_bleeds(s.bleeds||1);
    if(s.ground)core.crowd_ground(s.ground);
    // Boxes as the bench gives them, and rails with their two ends.
    const things=Array.from({length:7},(_,k)=>s.thing?floats(core.crowd_thing(s.thing)+k*28,7).slice():[0]);
    this.boxes=things.filter(t=>t[0]===1).map(t=>t.slice(1));this.rails=things.filter(t=>t[0]===2).map(t=>[t.slice(1,4),t.slice(4,7)]);
    this.lies=new Set(s.lies||s.bodies.flatMap((b,i)=>b.lies?[i]:[]));if(this.lies.size)core.crowd_lay([...this.lies].reduce((a,i)=>a|1<<i,0));
    if(s.how==='hold')(s.brings||[s.weapon]).forEach((weapon,id)=>core.crowd_arm(id,weapon));
    if(this.fiery)s.bodies.forEach((b,i)=>core.crowd_rolls(i,b.rolls??s.reacts==='roll'));
    const n=s.bodies.length,room=floats(core.crowd_room(),n*N*6).slice(),table=floats(core.cast_table(),88).slice(),g=s.ground||0,layer=floats(core.cast_layers()+g*8,2).slice();
    this.tracks=s.bodies.map((b,i)=>track({name:b.name||WHO[b.who],ink:INKS[i],extra:[],prints:[],body:b,ground:g,layer,
      traits:table.slice(b.who*8,b.who*8+8),room:Array.from({length:N},(_,k)=>Array.from(room.subarray((i*N+k)*6,(i*N+k+1)*6)))}));
    this.record();
    this.plan=s.plan.flatMap(({s:at,main,...e})=>{
      const all=!main?[e]:e.type==='blow'?blows(s):e.type==='weapon'?strikes(s):e.type==='shoot'?[e]:e.type==='ignite'?lights(s):[{...e,angle:e.angle??s.angle,power:s.power}];
      return all.map(e=>({...e,...e.type==='aim'&&!e.to&&{part:(Array.isArray(s.place)?s.place:SPOTS[s.place][1])[0][0]},main,plan:true,t:WAIT+Math.round(at*RATE)}));
    });
    // Without its plan everybody waits for you, whoever has a target still aims.
    this.events=s.calm?this.plan.filter(e=>e.type==='aim'):this.plan;
  }
  apply(e){
    if(e.type==='push')core.crowd_push(e.id,e.angle,e.power);
    else if(e.type==='walk')core.crowd_walk(e.id,e.angle+180,e.power);
    else if(e.type==='aim')e.to?core.crowd_aim_at(e.id,...e.to):core.crowd_aim(e.id,e.who,e.part);
    else if(e.type==='shoot')core.crowd_attack(e.id);
    else if(e.type==='arm')core.crowd_arm(e.id,e.weapon);
    else if(e.type==='wake'){core.crowd_seek(e.id,!!e.holds);core.crowd_wake(e.id)}
    else if(e.type==='rolls')this.tracks.forEach((_,id)=>core.crowd_rolls(id,e.on));
    else if(e.type==='faint')core.crowd_out(e.id);
    else if(e.type==='ignite')core.crowd_ignite(e.id,e.part);
    else if(e.type==='douse')this.tracks.forEach((_,id)=>core.crowd_douse(id));
    else if(e.type==='bleed')core.crowd_bleeds(e.power);
    else if(e.type==='blow'){
      e.given=core.crowd_blow(e.id,e.part,...e.at,e.angle,e.power,e.seconds);
      const [x,y,z,part]=floats(core.crowd_struck(),4);
      e.hit=[x,y,z];e.met=part;
    }else if(e.type==='heal')this.tracks.forEach((_,id)=>core.crowd_heal(id));
    else if(e.type==='weapon'){
      e.harm=core.crowd_strike(e.id,e.part,...e.at,...e.look||[0,0,0],e.angle,e.weapon,e.power);
      const f=floats(core.crowd_struck(),8);
      if(e.harm){e.hit=Array.from(f.subarray(0,3));e.met=f[3];e.way=Array.from(f.subarray(4,7))}
    }
  }
  step(){core.crowd_step(HZ/RATE)}
  record(){
    const f=floats(core.crowd_frame(),FRAME*this.tracks.length).slice();
    const h=(this.armed||this.fiery)&&floats(core.crowd_health(),HEALTH*this.tracks.length).slice();
    const w=this.held&&floats(core.crowd_wielded(),WIELDED*this.tracks.length).slice();
    const b=this.fiery&&floats(core.crowd_burns(),BURNS*this.tracks.length).slice();
    this.tracks.forEach((t,i)=>{
      tell(t,f,i*FRAME);
      // `crowd_out` lasts for good so that nobody wakes up in the middle, but it is only a faint.
      if(t.states.at(-1)===S.dead&&this.events.some(e=>e.type==='faint'&&e.id===i&&e.t<this.length))t.states[t.states.length-1]=S.out;
      if(this.lies.has(i)&&!this.events.some(e=>e.type==='wake'&&e.id===i&&e.t<this.length))t.states[t.states.length-1]=S.down;
      const x=t.extra.at(-1);
      if(b)x.fire=b.subarray(i*BURNS,i*BURNS+BURNS);
      if(h)x.health=h.subarray(i*HEALTH,i*HEALTH+HEALTH);
      if(w&&w[i*WIELDED])x.held=w.subarray(i*WIELDED,i*WIELDED+WIELDED);
    });
    if(this.tracks[0].layer[1]<0){
      const all=this.tracks.flatMap((_,i)=>{const p=floats(core.crowd_prints(i),N*9*5);let n=0;while(p[n+3]>0)n+=5;return Array.from(p.subarray(0,n))});
      this.tracks.at(-1).prints.push(Float32Array.from([...all,0,0,0,0,0]));
    }
    // Somebody was hit since the frame before.
    this.tracks.forEach((t,by)=>{
      const x=t.extra.at(-1).held,n=this.length-1;
      if(x&&x[10]>=0&&x[10]<HZ/RATE&&!this.hits.some(h=>h.by===by&&n-h.t<3))
        this.hits.push({by,t:n,weapon:x[1],id:x[20],met:x[21],harm:x[22],force:x[23],hit:Array.from(x.subarray(17,20)),way:Array.from(x.subarray(14,17))});
    });
  }
  last(i,type){return this.events.findLast(e=>e.t<=i&&(!type||e.type===type))}
  walking(i,id=0){const e=this.events.findLast(e=>e.t<=i&&e.type==='walk'&&e.id===id);return e?.power?e:null}
}

let bench;
export const PART=['Hips','Waist','Chest','Neck','Left shoulder','Left elbow','Left wrist','Right shoulder','Right elbow','Right wrist',
  'Left hip','Left knee','Left ankle','Right hip','Right knee','Right ankle'];
// And as the place a blow landed.
export const STRUCK=['hips','belly','chest','head','left upper arm','left forearm','left hand','right upper arm','right forearm','right hand',
  'left thigh','left shin','left foot','right thigh','right shin','right foot'];
export class Bench extends Live{
  constructor(s){
    super();
    this.before=RATE;this.setup=s;this.end=s.seconds*RATE;this.mind=0;this.on=[true,true,true];
    core.bench_reset(s.scene||0,0);this.on.forEach((on,k)=>core.bench_switch(k,on));
    if(!bench){
      const t=floats(core.bench_table(),N*10).slice();
      bench=Array.from({length:N},(_,i)=>{const r=t.subarray(i*10,i*10+10);return {axes:r[0],range:[[r[1],r[2]],[r[3],r[4]],[r[5],r[6]]],neutral:[r[7],r[8],r[9]]}});
    }
    this.table=bench;
    this.boxes=Array.from({length:core.bench_box_count()},(_,i)=>floats(core.bench_boxes()+i*24,6).slice());
    this.tracks=[track({name:'Yatmaz',ink:INKS[0],extra:[],ground:0,layer:[0,0]})];
    this.record();
    this.events={faint:[{type:'mind',k:1}],push:[{type:'touch',part:2,dir:[1,0,0],power:60}],float:[{type:'switch',k:0,on:false},{type:'mind',k:1}]}[s.event]?.map(e=>({...e,t:RATE}))||[];
  }
  apply(e){
    if(e.type==='touch')core.bench_push(e.part,...e.dir.map(x=>x*e.power));
    else if(e.type==='mind')core.bench_mind(e.k);
    else if(e.type==='switch')core.bench_switch(e.k,e.on);
    else if(e.type==='forearm')core.bench_forearm();
  }
  step(){core.bench_step(HZ/RATE)}
  record(){
    const f=floats(core.bench_frame(),FRAME+N*3).slice(),[t]=this.tracks;
    add(t,f.subarray(HEAD,FRAME),[f[3],f[4],f[5]],PLAIN[f[1]],f[1]>1);
    t.extra.push({past:f[6],angles:f.subarray(FRAME),mind:f[2],stands:f[0]});
  }
  // Which switches and which state of mind hold at frame `i`.
  at(i){
    const on=[true,true,true];let mind=0;
    for(const e of this.events)if(e.t<=i){if(e.type==='switch')on[e.k]=e.on;if(e.type==='mind')mind=e.k}
    return {on,mind};
  }
}

// Numbers for the graph, all of one track at frame `i`.
const spot=(t,i,k)=>t.poses[i].subarray(k*7);
export const METRICS=[['com','Height of the center of mass'],['3','Height of the head'],['0','Height of the hips'],['6','Height of the left hand'],['9','Height of the right hand'],['12','Height of the left foot'],['15','Height of the right foot'],
  ['shift','Distance from the start'],['walk','Way of the feet'],['past','Largest joint overshoot'],['joint','Angle of the chosen joint']];
export function series(take,t,key,joint){
  const n=t.poses.length,from=t.centers[Math.min(take.before,n-1)],s=t.scale;
  if(key==='past'||key==='joint')return t.extra?t.extra.map(e=>key==='past'?Math.max(0,e.past):e.angles[joint*3]):[];
  if(key==='com')return t.centers.map(c=>c[1]*s);
  if(key==='shift')return t.centers.map(c=>Math.hypot(c[0]-from[0],c[2]-from[2])*s);
  if(key==='walk'){let sum=0;return t.poses.map((_,i)=>{if(i>take.before)for(const k of [12,15]){const a=spot(t,i,k),b=spot(t,i-1,k);sum+=Math.hypot(a[0]-b[0],a[2]-b[2])*s}return sum})}
  return t.poses.map((_,i)=>spot(t,i,Number(key))[1]*s);
}

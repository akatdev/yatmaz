// The stage: up to three bodies next to each other under one camera, or everybody of a
// crowd in one picture, drawn the way the videos are. It draws a take (source.js) at any moment, also between two frames.
import * as T from 'three';
import {createBody,LIMBS} from '../bodies.js';
import {createEye,FOV} from '../eye.js';
import {createGround} from '../grounds.js';
import {createArms,LEAD,REST} from './weapons.js';
import {createFire,createChar} from './flames.js';
import {WEAPONS} from './scenarios.js';

const AIR=0x171c24,WATER=0x1d4a63,N=16,MOST=5,RATE=60;
const up=new T.Vector3(0,1,0);
function makePanel(){
  const scene=new T.Scene();scene.fog=new T.Fog(AIR,8,15);
  scene.add(new T.HemisphereLight(0xf7fbff,0x7b8098,1.7));
  const sun=new T.DirectionalLight(0xfff4ea,2.1);
  sun.castShadow=true;sun.shadow.mapSize.set(1024,1024);
  Object.assign(sun.shadow.camera,{left:-2.5,right:2.5,top:2.5,bottom:-2.5});sun.shadow.normalBias=.012;sun.shadow.radius=4;
  const floor=new T.Mesh(new T.PlaneGeometry(24,24),new T.ShadowMaterial({opacity:.32}));
  floor.rotation.x=-Math.PI/2;floor.receiveShadow=true;
  const grid=new T.GridHelper(24,48,0x8697aa,0x596474);
  Object.assign(grid.material,{transparent:true,opacity:.3,depthWrite:false});grid.position.y=.002;
  // Everything that has the size of the body: a child's world is drawn smaller.
  const own=new T.Group();
  const shoves=Array.from({length:MOST},()=>new T.ArrowHelper(new T.Vector3(1,0,0),new T.Vector3(),.5,0xffcc60,.14,.1));
  const bar=new T.Mesh(new T.CylinderGeometry(.02,.02,1,20),new T.MeshStandardMaterial({color:0xc9d3df,metalness:.5,roughness:.35}));bar.castShadow=true;
  // Drawn against the back, a litre for every kilogram.
  const bag=new T.Mesh(new T.BoxGeometry(.9,1.3,.6),new T.MeshStandardMaterial({color:0x8a6a48,roughness:.8}));bag.castShadow=true;
  const steps=new T.Group();
  const paths=shoves.map(()=>{const l=new T.Line(new T.BufferGeometry(),new T.LineBasicMaterial({transparent:true,opacity:.9,depthTest:false,toneMapped:false}));l.renderOrder=5;l.frustumCulled=false;return l});
  own.add(...shoves,...paths,bar,bag);scene.add(sun,sun.target,floor,grid,own,steps);
  return {scene,sun,floor,grid,own,shoves,bar,bag,steps,paths,ground:createGround(scene),arms:createArms(own),bodies:{},done:0};
}
const stone=new T.MeshStandardMaterial({color:0x3a4350,roughness:.85});

export function createStage(canvas,{changed,freed,tapped}){
  const renderer=new T.WebGLRenderer({canvas,antialias:true,alpha:true,preserveDrawingBuffer:true});
  renderer.setPixelRatio(Math.min(2,devicePixelRatio));
  renderer.shadowMap.enabled=true;renderer.toneMapping=T.ACESFilmicToneMapping;
  const camera=new T.PerspectiveCamera(FOV,1,.05,60),panels=[makePanel(),makePanel(),makePanel()];
  const eye=createEye(canvas,camera,{changed,freed,tapped:tapped&&(e=>touch(e))});
  const at=Array.from({length:N},()=>new T.Vector3()),turn=at.map(()=>new T.Quaternion()),q=new T.Quaternion(),v=new T.Vector3();
  let take,trackCount=0,boxes=[],shown=null;
  // Side by side, or below each other where that would make them tiny.
  const layout=(w,h,n)=>n>1&&w/n<200&&h>260?Array.from({length:n},(_,i)=>[0,h*i/n,w,h/n]):Array.from({length:n},(_,i)=>[w*i/n,0,w/n,h]);
  // The pose at a moment that may lie between two frames.
  function read(t,time){
    const last=t.poses.length-1,i=Math.min(last,Math.floor(time)),f=time>i&&i<last?time-i:0,a=t.poses[i],b=f?t.poses[i+1]:a;
    for(let k=0;k<N;k++){
      const o=k*7;at[k].set(a[o],a[o+1],a[o+2]);
      if(f)at[k].lerp(v.set(b[o],b[o+1],b[o+2]),f);
      turn[k].set(a[o+3],a[o+4],a[o+5],a[o+6]);if(f)turn[k].slerp(q.set(b[o+3],b[o+4],b[o+5],b[o+6]),f)
    }
    return i;
  }
  // Which part of whom lies under the pointer, and where on it in its own axes. On the
  // bench and among bodies of their own worlds only the first one counts.
  function touch(e){
    const box=canvas.getBoundingClientRect(),[x,y,w,h]=boxes[0]||[0,0,1,1],px=e.clientX-box.left-x,py=e.clientY-box.top-y;
    if(!shown||px>w||py>h)return;
    camera.aspect=w/h;aim(0);
    const ray=new T.Raycaster();ray.setFromCamera(new T.Vector2(px/w*2-1,1-py/h*2),camera);
    const size=[.17,.15,.19,.14,.11,.1,.1,.11,.1,.1,.14,.14,.12,.14,.14,.12];
    const top=new T.Vector3(),low=new T.Vector3(),on=new T.Vector3();
    let best=null,near=1;
    (take.together?take.tracks:take.tracks.slice(0,1)).forEach((t,id)=>{
      read(t,shown.time);
      at.forEach((p,k)=>{
        // Limbs are long, everything else is round enough.
        const long=[4,5,7,8,10,11,13,14].includes(k)?LIMBS[k][1]*.85:0;
        top.set(0,long,0).applyQuaternion(turn[k]).add(p);low.set(0,-long,0).applyQuaternion(turn[k]).add(p);
        const d=Math.sqrt(ray.ray.distanceSqToSegment(low,top,on))/size[k];
        if(d<near){near=d;best={id,part:k,at:on.clone().sub(p).applyQuaternion(turn[k].clone().invert()).toArray(),look:ray.ray.direction.toArray()}}
      });
    });
    if(best)tapped(best);
  }
  // Everybody of a crowd in one picture, from as far as they are apart.
  function aimAll(){
    const {width,height}=boxes[0]&&{width:boxes[0][2],height:boxes[0][3]},all=take.tracks.map(t=>{
      const i=Math.min(t.at.length-1,Math.floor(shown.time)),a=t.at[i],b=t.at[Math.min(i+1,t.at.length-1)],part=shown.time-i;
      return [a[0]+(b[0]-a[0])*part,a[1]+(b[1]-a[1])*part];
    });
    const mid=k=>(Math.min(...all.map(p=>p[k]))+Math.max(...all.map(p=>p[k])))/2,focus=new T.Vector3(mid(0),take.held?1:.85,mid(1));
    const wide=Math.max(...all.map(p=>Math.hypot(p[0]-focus.x,p[1]-focus.z)));
    camera.aspect=width/height;
    return {focus,...eye.place(focus.clone(),Math.max(take.held?5.2+wide*.7:take.armed?4.1+wide*1.5:5+wide*.8,eye.reach((take.held?3:take.armed?2.7:2.1)+2*wide,camera.aspect)),height)};
  }
  function aim(k){
    if(take.together)return aimAll();
    const t=take.tracks[k],[,,w,h]=boxes[k],i=Math.min(t.at.length-1,Math.floor(shown.time)),s=t.scale,tall=Math.max(...take.tracks.map(t=>t.scale));
    const [surface,bed]=t.layer,soft=surface>1.5||bed<-1;
    // Deep water and snow lift or bury the body, a staircase needs more room.
    const y=take.boxes?.length?1.3:surface>1.5?t.at[i][2]-.15:bed<-1?.1:.95*tall;
    const f=t.at[Math.min(i+1,t.at.length-1)],part=shown.time-i;
    const x=t.at[i][0]+(f[0]-t.at[i][0])*part,z=t.at[i][1]+(f[1]-t.at[i][1])*part,focus=new T.Vector3(x*s,y,z*s);
    const far=take.boxes?.length?7:soft?5.4:5.2*(.25+.75*tall);
    return {focus,...eye.place(focus.clone(),Math.max(far,eye.reach(take.boxes?.length?4.2:1.9*tall,camera.aspect)),h)};
  }
  return {
    eye,
    away(){const d=camera.getWorldDirection(new T.Vector3());d.y=0;return d.lengthSq()>.01?d.normalize().toArray():[1,0,0]},
    boxes:()=>boxes,
    set(next){
      take=next;
      for(const p of panels)Object.assign(p.sun.shadow.camera,next.together?{left:-4,right:4,top:4,bottom:-4}:{left:-2.5,right:2.5,top:2.5,bottom:-2.5}).updateProjectionMatrix();
      (next.together?take.tracks.slice(0,1):take.tracks).forEach((t,i)=>{
        const p=panels[i],[x,,z]=t.centers[0],soft=t.layer[1]<0;
        p.floor.visible=p.grid.visible=!soft;p.done=0;p.own.scale.setScalar(t.scale);p.fresh=()=>p.ground.lay(t.ground,t.layer,x,z);p.fresh();
        p.bar.visible=!!t.bar;
        if(t.bar){
          const [a,b]=t.bar.map(e=>new T.Vector3().fromArray(e)),along=b.clone().sub(a);
          p.bar.position.copy(a).add(b).multiplyScalar(.5);p.bar.scale.y=along.length();p.bar.quaternion.setFromUnitVectors(up,along.normalize());
        }
        p.steps.clear();
        for(const b of (i===0&&take.boxes)||[]){
          const m=new T.Mesh(new T.BoxGeometry(b[3]*2,b[4]*2,b[5]*2),stone);m.position.fromArray(b);m.castShadow=m.receiveShadow=true;p.steps.add(m);
        }
        for(const ends of (i===0&&take.rails)||[]){
          const [a,b]=ends.map(e=>new T.Vector3().fromArray(e)),along=b.clone().sub(a),m=new T.Mesh(p.bar.geometry,p.bar.material);
          m.position.copy(a).add(b).multiplyScalar(.5);m.scale.y=along.length();m.quaternion.setFromUnitVectors(up,along.normalize());m.castShadow=true;p.steps.add(m);
        }
      });
    },
    draw(time,{model,trail,ready=[]}){
      shown={time};
      const w=canvas.clientWidth,h=canvas.clientHeight,r=renderer.getPixelRatio();
      if(!w||!h)return;
      if(canvas.width!==Math.floor(w*r)||canvas.height!==Math.floor(h*r))renderer.setSize(w,h,false);
      renderer.setScissorTest(false);renderer.setClearColor(AIR,0);renderer.clear();renderer.setScissorTest(true);
      boxes=layout(w,h,take.together?1:take.tracks.length);
      boxes.forEach((box,n)=>{
        const p=panels[n],[x,y,bw,bh]=box,all=take.together?take.tracks:[take.tracks[n]],keys=all.map(t=>t.ink);
        for(const k in p.bodies)if(!keys.includes(k))p.bodies[k].hide();
        p.paths.forEach((l,k)=>{l.visible=trail&&k<all.length});
        let t,i;
        all.forEach((one,k)=>{
          t=one;i=read(t,time);
          body(p,t,keys[k],model);
          if(trail){p.paths[k].material.color.set(t.ink);p.paths[k].geometry.setFromPoints(t.centers.slice(0,i+1).map(c=>new T.Vector3(...c)))}
        });
        // Prints in snow stay, so going back means a fresh layer.
        if(t.prints?.length){
          if(p.done>i+1){p.fresh();p.done=0}
          for(;p.done<=i;p.done++)p.ground.press(t.prints[p.done]);
        }
        const kilos=take.bag?.(i)||0,size=Math.cbrt(kilos/1000/.7);
        p.bag.visible=kilos>0;
        if(kilos){p.bag.quaternion.copy(turn[2]);p.bag.scale.setScalar(size);p.bag.position.copy(at[2]).add(v.set(0,0,-.1-.3*size).applyQuaternion(turn[2]))}
        if(take.fiery)(p.fire??=createFire(p.own)).draw(take.tracks,time);else p.fire?.away();
        if(take.armed)arms(p.arms,time,i,ready);else p.arms.away();
        camera.aspect=bw/bh;
        const {focus,dist}=aim(n);
        const arrows=take.together?crowdArrows(i):[shoveAt(t,n,i)];
        p.shoves.forEach((s,k)=>{const a=arrows[k];s.visible=!!a;if(a){s.setDirection(a.dir);s.position.copy(a.from)}});
        Object.assign(p.scene.fog,{near:dist+3.4,far:dist+10.4});
        p.sun.position.copy(focus).setY(0).add(v.set(-2,6,3.5));p.sun.target.position.copy(focus).setY(0);
        for(const o of [p.floor,p.grid])o.position.set(Math.round(focus.x),o.position.y,Math.round(focus.z));
        // Seen from under the surface everything is blue.
        const dives=camera.position.y<t.layer[0];
        p.scene.fog.color.set(dives?WATER:AIR);renderer.setClearColor(WATER,dives?1:0);
        renderer.setViewport(x,h-y-bh,bw,bh);renderer.setScissor(x,h-y-bh,bw,bh);
        renderer.render(p.scene,camera);
      });
    }
  };
  function body(p,t,key,model){
    const b=p.bodies[key]??=createBody(p.own,t.ink);
    b.pose(model,(k,a,b)=>{a.copy(at[k]);b.copy(turn[k])},t.room,t.long);
    // Burnt once, the body carries it until it is drawn for another scenario.
    if(take.fiery||b.char)(b.char??=createChar()).on(b.root(model),at,turn,take.fiery&&t.extra[Math.min(t.extra.length-1,Math.floor(shown.time))].fire);
  }
  // Every weapon where it is at this moment and every mark it has left. `ready` are the ones
  // that wait for the next strike.
  function arms(p,time,i,ready){
    const spots=take.tracks.map(t=>{read(t,time);return at.map((a,k)=>[a.clone(),turn[k].clone()])});
    const place=(id,part,local)=>local.clone().applyQuaternion(spots[id][part][1]).add(spots[id][part][0]);
    // Where it will meet the skin is known only once it has.
    const before=e=>{
      const to=place(e.id,e.part,v.fromArray(e.at)),a=e.angle*Math.PI/180,dir=new T.Vector3(Math.cos(a),Math.min(0,to.y-1.3)/1.5,Math.sin(a)).normalize();
      return {to:to.addScaledVector(dir,-.1),dir};
    };
    const met=e=>{
      if(!e.spot||e.of!==e.hit){
        const o=e.met*7,pose=take.tracks[e.id].poses[e.t],back=new T.Quaternion(...pose.subarray(o+3,o+7)).invert();
        e.of=e.hit;e.way3=new T.Vector3(...e.way).normalize();
        e.spot=new T.Vector3(...e.hit).sub(new T.Vector3(...pose.subarray(o,o+3))).applyQuaternion(back);e.out=e.way3.clone().negate().applyQuaternion(back);
        e.along=new T.Vector3(0,1,0).cross(e.way3).applyQuaternion(back);
      }
      return {to:place(e.id,e.met,e.spot),dir:e.way3};
    };
    p.begin();
    const busy=new Set(),healed=take.events.findLast(e=>e.type==='heal'&&e.t<=i)?.t??-1;
    for(const e of [...take.events].reverse())if(e.type==='weapon'){
      const s=(time-e.t)/RATE,known=e.harm&&e.t<take.length,kind=WEAPONS[e.weapon][1];
      if(s>=-LEAD&&s<REST&&!busy.has(e.id)){
        busy.add(e.id);
        let {to,dir}=known?met(e):before(e);
        const w=(s+LEAD)/.18;
        if(e.old&&w<1){const o=before(e.old);to=o.to.lerp(to,w*w*(3-2*w));dir=o.dir.lerp(dir,w).normalize()}
        p.weapon(kind,s,to,dir);
      }
      if(known&&s>=0&&e.t>=healed)p.mark(kind,place(e.id,e.met,e.spot||met(e)&&e.spot),e.out.clone().applyQuaternion(spots[e.id][e.met][1]),e.along.clone().applyQuaternion(spots[e.id][e.met][1]));
    }
    for(const e of take.hits||[])if(e.id>=0&&e.harm&&e.t<=i&&e.t<take.length){
      const kind=WEAPONS[e.weapon][1];met(e);
      p.mark(kind,place(e.id,e.met,e.spot),e.out.clone().applyQuaternion(spots[e.id][e.met][1]),e.along.clone().applyQuaternion(spots[e.id][e.met][1]));
    }
    if(take.held)for(const t of take.tracks){
      const a=t.extra[i]?.held,b=t.extra[i+1]?.held||a,f=time-i;
      if(!a)continue;
      p.held(WEAPONS[a[1]][1],new T.Vector3(a[2],a[3],a[4]).lerp(v.set(b[2],b[3],b[4]),f),new T.Quaternion(a[5],a[6],a[7],a[8]).slerp(q.set(b[5],b[6],b[7],b[8]),f),
        a[10]<0?-1:a[10]/120+f/RATE,new T.Vector3(a[17],a[18],a[19]));
    }
    for(const e of ready)if(!busy.has(e.id)&&spots[e.id]){const {to,dir}=before(e);p.weapon(WEAPONS[e.weapon][1],-LEAD,to,dir)}
  }
  // Every blow and push of the last moment, and the way of everybody who walks.
  function crowdArrows(i){
    const out=[];
    for(const e of take.events)if(e.t<=i&&i<=e.t+22&&(e.type==='push'||e.type==='blow'&&e.given)){
      const a=e.angle*Math.PI/180,dir=new T.Vector3(Math.cos(a),0,Math.sin(a)),pose=take.tracks[e.id].poses[e.t];
      out.push({dir,from:new T.Vector3(...e.hit||pose.subarray(14,17)).addScaledVector(dir,e.hit?-.53:-.7)});
    }
    take.tracks.forEach((t,id)=>{
      const e=take.walking(i,id);
      if(e&&out.length<MOST){const a=e.angle*Math.PI/180,dir=new T.Vector3(-Math.cos(a),0,-Math.sin(a)),c=t.at[Math.min(i,t.at.length-1)];out.push({dir,from:new T.Vector3(c[0],.03,c[1]).addScaledVector(dir,.3)})}
    });
    return out.slice(0,MOST);
  }
  // The yellow arrow: a push for a moment, a walk for as long as it lasts.
  function shoveAt(t,n,i){
    const walk=take.walking?.(i);
    if(walk){const a=walk.angle*Math.PI/180,dir=new T.Vector3(-Math.cos(a),0,-Math.sin(a)),c=t.at[i];return {dir,from:new T.Vector3(c[0],.03,c[1]).addScaledVector(dir,.55)}}
    const e=take.events.findLast(e=>e.t<=i&&e.type!=='mind'&&e.type!=='switch'&&e.type!=='bag'&&e.type!=='walk'&&e.type!=='forearm');
    if(!e||i>e.t+(e.type==='brake'?300/e.power:22))return null;
    let part=2,dir;
    if(e.type==='touch'){if(n)return null;part=e.part;dir=new T.Vector3(...e.dir)}
    else if(e.angle!==undefined){const a=e.angle*Math.PI/180;dir=new T.Vector3(Math.cos(a),0,Math.sin(a))}
    else return null;
    const o=part*7,pose=t.poses[Math.min(e.t,t.poses.length-1)];
    return {dir,from:new T.Vector3(pose[o],pose[o+1]-(part===10?.15:0),pose[o+2]).addScaledVector(dir,-.7)};
  }
}

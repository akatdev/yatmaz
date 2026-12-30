// The two ways a body is drawn. Input is always 16 part positions and rotations.
import * as T from 'three';
import { createCharacter } from './model.js';

const Y=new T.Vector3(0,1,0);
// Where each part hangs on its parent, in its own axes: `anchors().1` in rig.rs.
export const LIMBS=[[0,0,0],[0,-.088,0],[0,-.161,0],[0,-.149,0],[0,.157,0],[0,.137,0],[0,.074,0],[0,.157,0],[0,.137,0],[0,.074,0],
  [0,.219,0],[0,.219,0],[0,.012,-.058],[0,.219,0],[0,.219,0],[0,.012,-.058]];
// The height of the foot's centre when it stands flat.
const SOLE=.056;
export const MODELS={dummy:'Plain dummy',robot:'Robot'};

const hang=(at,turn)=>{
  const local=LIMBS.map(a=>new T.Vector3(...a)),world=local.map(()=>new T.Vector3());
  // `long` holds the length of every bone of a body with other bones, a child.
  return long=>{world.forEach((j,k)=>j.copy(local[k]).multiplyScalar(long?.[k]??1).applyQuaternion(turn[k]).add(at[k]));return world};
};
function dummy(scene,ink,at,turn){
  const root=new T.Group();scene.add(root);
  const paint=new T.MeshStandardMaterial({color:ink,roughness:.42,metalness:.2});
  const bright=new T.MeshStandardMaterial({color:0xdde4ee,roughness:.36,metalness:.25});
  const dark=new T.MeshStandardMaterial({color:0x0f1622,roughness:.25,metalness:.4});
  const mesh=(geo,mat,parent=root)=>{const m=new T.Mesh(geo,mat);m.castShadow=true;parent.add(m);return m};
  const ball=new T.SphereGeometry(1,24,16);
  const solid=(k,mat,size,y=0)=>{
    const g=new T.Group(),m=mesh(ball,mat,g);
    m.scale.set(...size);m.position.y=y;root.add(g);
    return {g,k,m,size,y};
  };
  const parts=[solid(0,paint,[.15,.1,.1]),solid(2,paint,[.165,.165,.115]),solid(3,paint,[.095,.128,.108]),
    solid(6,bright,[.047,.062,.05]),solid(9,bright,[.047,.062,.05]),
    solid(12,bright,[.052,.036,.135],.036-SOLE),solid(15,bright,[.052,.036,.135],.036-SOLE)];
  // A dark visor and a chest badge show which way the body faces.
  const visor=mesh(ball,dark,parts[2].g);visor.scale.set(.074,.033,.05);visor.position.set(0,.016,.068);
  const badge=mesh(ball,bright,parts[1].g);badge.scale.set(.05,.016,.012);badge.position.set(0,.05,.106);
  const J=hang(at,turn);
  const joints=[[4,.058],[7,.058],[5,.046],[8,.046],[6,.036],[9,.036],[10,.078],[13,.078],[11,.06],[14,.06],[12,.045],[15,.045]]
    .map(([k,r])=>{const m=mesh(ball,[5,6,8,9,11,12,14,15].includes(k)?bright:paint);m.scale.setScalar(r);return {m,k,r}});
  // [from, to, radius at from, radius at to]. Below 16 a joint, from 16 on a part centre.
  const rods=[[4,5,.053,.042],[5,6,.043,.033],[7,8,.053,.042],[8,9,.043,.033],[10,11,.077,.056],[11,12,.055,.04],
    [13,14,.077,.056],[14,15,.055,.04],[4,7,.055,.055],[10,13,.078,.078],[16,18,.095,.108],[18,19,.05,.045]]
    .map(([a,b,ra,rb])=>({a,b,m:mesh(new T.CylinderGeometry(ra,rb,1,20),paint)}));
  const d=new T.Vector3();
  // A belly of its own, only for bodies that are not built like the normal one.
  const belly=solid(1,paint,[.15,.165,.104]);belly.g.visible=false;
  const thick=(m,r,k,room)=>{const [x,,z]=room[k];m.scale.x=r*x;m.scale.z=r*z};
  const grow=room=>{
    belly.g.visible=room[1][0]!==1;
    for(const {k,m,size,y} of [...parts.slice(0,2),belly]){
      const [x,h,z,left,up,front]=room[k];
      m.scale.set(size[0]*x,size[1]*h,size[2]*z);m.position.set(left,y+up,front);
    }
    // The larger head of a child.
    const [x,h,z,left,up,front]=room[3],head=parts[2];
    head.m.scale.set(head.size[0]*x,head.size[1]*h,head.size[2]*z);head.m.position.set(left,up,front);
    visor.scale.set(.074*x,.033*h,.05*z);visor.position.set(left,.016*h+up,.068*z+front);
    badge.position.z=.106*room[2][2]+room[2][5];
    rods.forEach(({m,a,b})=>{if(a<16)thick(m,1,b===7||b===13?0:a,room)});
    joints.forEach(({m,k,r})=>{if(k<14&&k!==12)m.scale.setScalar(r*room[k][0])});
  };
  let last;
  return {root,update(room,long){
    if(room&&room!==last)grow(last=room);
    const joint=J(long),node=i=>i<16?joint[i]:at[i-16];
    for(const {g,k} of [...parts,belly]){g.position.copy(at[k]);g.quaternion.copy(turn[k])}
    for(const {m,k} of joints)m.position.copy(joint[k]);
    for(const {a,b,m} of rods){
      d.subVectors(node(a),node(b));
      m.position.copy(node(b)).addScaledVector(d,.5);
      m.scale.y=Math.max(.001,d.length());
      m.quaternion.setFromUnitVectors(Y,d.normalize());
    }
  }};
}

// The model's colours are made for a light arena. Copies keep model.js untouched:
// the painted parts take the panel colour and the near black parts are lifted.
function restyle(parts,ink){
  const made=new Map();
  const paint=m=>{
    if(!m.isMeshStandardMaterial)return m;
    if(!made.has(m)){
      const copy=m.clone(),hsl=m.color.getHSL({},T.SRGBColorSpace);
      if(hsl.s>.6&&hsl.l>.25){
        const c=new T.Color(ink);
        if(hsl.l<.45)c.multiplyScalar(.45);
        else if(hsl.l>.6)c.lerp(new T.Color(0xffffff),.3);
        copy.color.copy(c);
      }else if(hsl.l<.35)copy.color.setHSL(hsl.h,hsl.s*.6,hsl.l+.2,T.SRGBColorSpace);
      else copy.color.multiplyScalar(.82);
      copy.metalness=Math.min(copy.metalness,.22);
      made.set(m,copy);
    }
    return made.get(m);
  };
  parts.forEach(p=>p.traverse(o=>{if(o.isMesh)o.material=paint(o.material)}));
}
function robot(scene,ink,at,turn){
  const root=new T.Group();scene.add(root);
  const parts=createCharacter(root,1);restyle(parts,ink);
  const copy=()=>parts.forEach((p,k)=>{p.position.copy(at[k]);p.quaternion.copy(turn[k])});
  return {root,update(room){
    copy();
    // Its shapes hang on the parts themselves, so the whole part grows and moves.
    room?.forEach(([x,y,z,...to],k)=>{parts[k].scale.set(x,y,z);parts[k].position.add(new T.Vector3(...to).applyQuaternion(turn[k]))});
  }};
}

// One drawn body. `pose(read)` takes a function that fills position and rotation of part k.
export function createBody(scene,ink){
  const at=Array.from({length:16},()=>new T.Vector3()),turn=at.map(()=>new T.Quaternion());
  const make={dummy,robot},made={};
  // `room` holds six numbers per part for a body of another build, `World::room`.
  return {pose(model,read,room,long){
    at.forEach((p,k)=>read(k,p,turn[k]));
    made[model]??=make[model](scene,ink,at,turn);
    for(const k in made)made[k].root.visible=k===model;
    made[model].update(room,long);
  },root:model=>made[model].root,
  hide(){for(const k in made)made[k].root.visible=false}};
}

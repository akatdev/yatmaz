// The weapons as they are drawn: their shapes, how each one moves up to its hit and away again,
// and the marks they leave on a body. Only pictures: what a hit does is worked out in the core.
import * as T from 'three';

// Seconds from the first move to the hit, and for how long a weapon is busy after it.
export const LEAD=.35,REST=.6;
const Y=new T.Vector3(0,1,0),Z=new T.Vector3(0,0,1);
const smooth=x=>{x=Math.min(1,Math.max(0,x));return x*x*(3-2*x)};
const steel=new T.MeshStandardMaterial({color:0xd8e0ea,roughness:.25,metalness:.6}),dark=new T.MeshStandardMaterial({color:0x8c9bb0,roughness:.4,metalness:.35}),
  black=new T.MeshStandardMaterial({color:0x566273,roughness:.55,metalness:.2}),wood=new T.MeshStandardMaterial({color:0xb07a45,roughness:.75}),brass=new T.MeshStandardMaterial({color:0xd9a441,roughness:.35,metalness:.5});
const flame=new T.MeshBasicMaterial({color:0xffd27a,transparent:true,opacity:.95,depthWrite:false,toneMapped:false}),trace=new T.MeshBasicMaterial({color:0xfff1c2,transparent:true,opacity:.85,depthWrite:false,toneMapped:false});
const wound=new T.MeshStandardMaterial({color:0xb3121a,emissive:0x5a0508,roughness:.5}),bruise=new T.MeshStandardMaterial({color:0x5b2a6e,emissive:0x1c0a26,roughness:.7});

const box=(mat,w,h,d,x,y,z,tilt=0)=>{const m=new T.Mesh(new T.BoxGeometry(w,h,d),mat);m.position.set(x,y,z);m.rotation.x=tilt;return m};
// A round bar along Z from `a` to `b`.
const bar=(mat,r,a,b,y=0,end=r)=>{const m=new T.Mesh(new T.CylinderGeometry(end,r,b-a,16),mat);m.rotation.x=Math.PI/2;m.position.set(0,y,(a+b)/2);return m};
// Guns have their muzzle and blades their point at the origin and look along Z.
const SHAPES={
  pistol:()=>[box(dark,.026,.034,.19,0,0,-.095),box(black,.024,.022,.15,0,-.026,-.1),box(black,.026,.11,.045,0,-.075,-.165,.22),box(dark,.008,.02,.04,0,-.05,-.12),bar(black,.008,-.01,.002)],
  revolver:()=>[bar(steel,.012,-.17,0),box(steel,.012,.012,.15,0,.014,-.08),bar(dark,.024,-.23,-.17,-.006),box(steel,.02,.05,.1,0,-.006,-.21),box(wood,.026,.11,.04,0,-.075,-.265,.3),box(dark,.008,.02,.035,0,-.045,-.2)],
  rifle:()=>[bar(dark,.01,-.3,0),box(black,.045,.055,.24,0,-.004,-.4),box(dark,.04,.06,.24,0,0,-.62),box(black,.028,.17,.06,0,-.1,-.57,-.2),box(black,.03,.1,.04,0,-.075,-.7,.3),box(black,.035,.08,.22,0,-.02,-.86),box(dark,.02,.03,.12,0,.05,-.6)],
  sniper:()=>[bar(dark,.011,-.55,0),box(wood,.045,.05,.45,0,-.02,-.62),box(wood,.045,.1,.3,0,-.045,-.98,-.08),bar(black,.02,-.85,-.55,.055),box(dark,.03,.045,.2,0,.012,-.72)],
  shotgun:()=>[bar(dark,.014,-.6,0),bar(dark,.012,-.55,-.03,-.03),bar(wood,.025,-.42,-.22,-.03),box(dark,.042,.06,.22,0,-.008,-.7),box(wood,.042,.09,.3,0,-.05,-.95,-.12)],
  knife:()=>[box(steel,.004,.03,.13,0,0,-.075),(m=>{m.rotation.x=Math.PI/2;m.scale.x=.15;m.position.z=-.012;return m})(new T.Mesh(new T.ConeGeometry(.0205,.03,4,1,false,Math.PI/4),steel)),box(brass,.03,.045,.012,0,0,-.145),box(wood,.024,.03,.11,0,0,-.205)],
  spear:()=>[(m=>{m.rotation.x=Math.PI/2;m.scale.x=.3;m.position.z=-.1;return m})(new T.Mesh(new T.ConeGeometry(.036,.2,4),steel)),bar(brass,.018,-.24,-.2),bar(wood,.015,-1.9,-.22)],
  // These two are held at the origin and reach along Y.
  sword:()=>[box(steel,.008,.76,.042,0,.52,0),(m=>{m.scale.x=.2;m.position.y=.935;return m})(new T.Mesh(new T.ConeGeometry(.0297,.07,4,1,false,Math.PI/4),steel)),box(brass,.03,.028,.2,0,.13,0),box(wood,.03,.2,.034,0,.02,0),box(brass,.04,.04,.045,0,-.09,0)],
  club:()=>{const m=new T.Mesh(new T.CylinderGeometry(.036,.018,.82,18),wood),k=new T.Mesh(new T.CylinderGeometry(.026,.026,.02,16),wood),g=new T.Mesh(new T.CylinderGeometry(.0215,.0195,.2,16),black);m.position.y=.33;k.position.y=-.09;g.position.y=.02;return [m,k,g]}
};
// How far from the skin a gun waits, and how far from the hand the others strike. The small
// ones are drawn larger than they are, to be seen across a room.
const KINDS={pistol:{gun:true,gap:.55,size:1.8},revolver:{gun:true,gap:.55,size:1.7},rifle:{gun:true,gap:.65,size:1.1},sniper:{gun:true,gap:.65,size:1.1},shotgun:{gun:true,gap:.65,size:1.1},
  knife:{gap:.45,size:1.6,in:.1},spear:{gap:.5,size:1,in:.12},sword:{swings:.72,size:1.1},club:{swings:.62,size:1.15}};

// The same weapons in a hand: how large, and which place of the drawing the hand closes around.
const HELD={pistol:[1.15,-.07,-.165],revolver:[1.1,-.07,-.265],rifle:[.95,-.075,-.7],sniper:[1,-.07,-.86],shotgun:[.95,-.06,-.84],sword:[1],club:[1]};
const LAY=new T.Quaternion().setFromAxisAngle(new T.Vector3(1,0,0),Math.PI/2);

const burst=()=>{const g=new T.Group(),c=new T.Mesh(new T.ConeGeometry(.045,.2,10),flame),o=new T.Mesh(new T.SphereGeometry(.05,12,8),flame);c.rotation.x=Math.PI/2;c.position.z=.12;g.add(c,o);return g},flight=()=>new T.Mesh(new T.CylinderGeometry(.005,.005,1,6),trace);

// Everything of the scene that belongs to weapons. Each frame: `begin`, what is there, `end`.
export function createArms(root){
  const all=new Map();let used=new Map();
  const take=(key,make)=>{
    const n=used.get(key)||0,list=all.get(key)||all.set(key,[]).get(key);used.set(key,n+1);
    if(!list[n]){list[n]=make();list[n].traverse(o=>{if(o.isMesh)o.castShadow=o.material!==flame&&o.material!==trace});root.add(list[n])}
    list[n].visible=true;return list[n];
  };
  const q=new T.Quaternion(),m=new T.Matrix4(),x=new T.Vector3(),up=new T.Vector3(),b=new T.Vector3(),v=new T.Vector3();
  return {
    begin(){used=new Map();for(const list of all.values())for(const o of list)o.visible=false},
    // `s` seconds after the hit, less than 0 before it, at `hit` on the skin along `dir`.
    weapon(kind,s,hit,dir){
      const k=KINDS[kind],g=take(kind,()=>{const g=new T.Group();g.add(...SHAPES[kind]());g.scale.setScalar(k.size);return g});
      up.copy(Y).addScaledVector(dir,-dir.y).normalize();x.crossVectors(up,dir);
      if(k.swings){
        // Around the hand, which is beside the body: back, through to the skin and back again.
        const wide=s<0?-1.15-.75*smooth((s+LEAD)/(LEAD*.5))+1.9*smooth((s+LEAD*.42)/(LEAD*.42))**1.6:-1.15*smooth((s-.16)/.4);
        const r=k.swings*k.size;
        b.copy(x).multiplyScalar(Math.cos(wide)).addScaledVector(dir,Math.sin(wide)).addScaledVector(up,.18*Math.abs(wide)).normalize();
        g.position.copy(hit).addScaledVector(x,-r);
        v.copy(dir).addScaledVector(b,-dir.dot(b)).normalize();
        g.quaternion.setFromRotationMatrix(m.makeBasis(up.crossVectors(b,v),b,v));
        return;
      }
      g.quaternion.setFromRotationMatrix(m.makeBasis(x,up,dir));
      let back=k.gap;
      if(k.gun){
        const kick=s<0?0:smooth(s/.03)*(1-smooth((s-.05)/.25));
        g.position.copy(hit).addScaledVector(dir,-back-.07*kick).addScaledVector(up,.03*kick);
        g.quaternion.multiply(q.setFromAxisAngle(v.set(1,0,0),-.22*kick));
        if(s>=0&&s<.07){
          const f=take('flash',burst);
          f.position.copy(hit).addScaledVector(dir,-back);f.quaternion.setFromUnitVectors(Z,dir);f.scale.setScalar(kind==='shotgun'||kind==='sniper'?1.6:1);
          const t=take('trace',flight);
          t.position.copy(hit).addScaledVector(dir,-back/2);t.scale.y=back;t.quaternion.setFromUnitVectors(Y,dir);
        }
        return;
      }
      if(s<0)back+=.12*smooth((s+LEAD)/(LEAD*.5))-(back+.12)*smooth((s+LEAD*.4)/(LEAD*.4));
      else back=s<.22?-k.in*smooth(s/.05):-k.in+(back+k.in)*smooth((s-.22)/.3);
      g.position.copy(hit).addScaledVector(dir,-back);
    },
    // In somebody's hand or where it fell, as the core tells it: the grip at `at`, the barrel or
    // blade along Z of `turn`. `s` seconds after its last shot, which ended at `to`.
    held(kind,at,turn,s,to){
      const [size,y,z]=HELD[kind],gun=y!==undefined,g=take('held-'+kind,()=>{const g=new T.Group();g.add(...SHAPES[kind]());g.scale.setScalar(size);return g});
      g.position.copy(at);g.quaternion.copy(turn);
      if(!gun){g.quaternion.multiply(LAY);return}
      g.position.add(v.set(0,-y*size,-z*size).applyQuaternion(turn));
      if(!(s>=0&&s<.07))return;
      const f=take('flash',burst);
      f.position.copy(g.position);f.quaternion.copy(turn);f.scale.setScalar(kind==='shotgun'||kind==='sniper'?1.6:1);
      const t=take('trace',flight),long=Math.min(12,b.copy(to).sub(g.position).length());
      b.normalize();t.position.copy(g.position).addScaledVector(b,long/2);t.scale.y=long;t.quaternion.setFromUnitVectors(Y,b);
    },
    // What a hit leaves: a hole, a cut as long as the blade was in, or a bruise.
    mark(kind,at,out,along){
      const cut=kind==='sword',beaten=kind==='club',o=take(beaten?'bruise':'wound',()=>new T.Mesh(new T.SphereGeometry(1,16,12),beaten?bruise:wound));
      x.copy(along).addScaledVector(out,-along.dot(out)).normalize();
      o.quaternion.setFromRotationMatrix(m.makeBasis(x,v.crossVectors(out,x),out));
      o.position.copy(at);
      if(cut)o.scale.set(.075,.011,.022);else if(beaten)o.scale.set(.042,.034,.016);
      else{const r={knife:.017,spear:.024,shotgun:.034}[kind]||.014;o.scale.set(r,r,.02)}
    },
    away(){for(const list of all.values())for(const o of list)o.visible=false}
  };
}

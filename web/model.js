import * as T from 'three';
import { RoundedBoxGeometry } from './vendor/RoundedBoxGeometry.js';

const make = (color,roughness=.48,metalness=.1) => new T.MeshStandardMaterial({color,roughness,metalness});
const flex=make(0x202631,.76), joint=make(0x373f48,.38,.5), edge=make(0x151a23,.43,.3);
const ceramic=make(0xf1f3f5,.34,.17), visor=make(0x0a1421,.18,.55);
const unitBall=new T.SphereGeometry(1,24,16);

function attach(root,geo,mat,x=0,y=0,z=0) {
  const m=new T.Mesh(geo,mat);
  m.position.set(x,y,z);
  m.castShadow=m.receiveShadow=true;
  root.add(m);
  return m;
}
function oval(root,mat,x,y,z,w,h,d) {
  const m=attach(root,unitBall,mat,x,y,z);
  m.scale.set(w,h,d);
  return m;
}
function box(root,mat,x,y,z,w,h,d,r=.01) {
  return attach(root,new RoundedBoxGeometry(w,h,d,2,r),mat,x,y,z);
}
// Horizontal superellipse sections, [height, half width, depth, forward offset].
function shell(root,mat,sections,power=.84) {
  const pos=[],index=[],sides=32;
  const curve=a=>Math.sign(a)*Math.abs(a)**power;
  sections.forEach(([y,rx,rz,z=0],row)=>{
    for(let k=0;k<sides;k++) {
      const a=k*2*Math.PI/sides;
      pos.push(rx*curve(Math.sin(a)),y,z+rz*curve(Math.cos(a)));
      if(row) {
        const u=row*sides+k,v=row*sides+(k+1)%sides;
        index.push(u-sides,v-sides,u,v-sides,v,u);
      }
    }
  });
  const top=pos.length/3-sides;
  for(let k=1;k<sides-1;k++) index.push(0,k+1,k,top,top+k,top+k+1);
  const geo=new T.BufferGeometry();
  geo.setAttribute('position',new T.Float32BufferAttribute(pos,3));
  geo.setIndex(index);
  geo.computeVertexNormals();
  return attach(root,geo,mat);
}

function label(root,text,x,y,z,w,rotation=0) {
  const canvas=document.createElement('canvas');
  canvas.width=256;canvas.height=128;
  const c=canvas.getContext('2d');
  c.fillStyle='white';c.font='italic 1000 122px Arial';
  c.textAlign='center';c.fillText(text,128,109,245);
  const map=new T.CanvasTexture(canvas);
  const badge=attach(root,new T.PlaneGeometry(w,w*.5),new T.MeshBasicMaterial({map,transparent:true,depthWrite:false}),x,y,z);
  badge.rotation.y=rotation;
  badge.castShadow=false;
}

function pivot(group,x,y,z,r,side) {
  oval(group,flex,x,y,z,r,r,r);
  for (const [size,offset,mat] of [[.67,.75,joint],[.44,.88,edge],[.23,.91,joint]]) {
    const cap=attach(group,new T.CylinderGeometry(r*size,r*size,r*.18,20),mat,x+side*r*offset,y,z);
    cap.rotation.z=Math.PI/2;
  }
}

export function createCharacter(scene,id) {
  const skin=make(id?0x195de5:0xff4d1d,.365,.18);
  const dark=make(id?0x123da0:0xc22b0c,.5,.22);
  const trim=make(id?0x61aaff:0xff9860,.4);
  const num=id?'02':'01';
  const parts=Array.from({length:16},()=>new T.Group());
  scene.add(...parts);
  const [pelvis,waist,chest,head]=parts;
  // Pelvic harness and flexible midsection.
  shell(pelvis,flex,[[-.11,.111,.08],[-.068,.169,.11],[.026,.171,.114],[.095,.144,.095]]);
  shell(pelvis,edge,[[.008,.173,.119],[.058,.167,.113],[.073,.15,.105]]);
  box(pelvis,joint,0,.037,.115,.092,.047,.017,.007);
  box(pelvis,skin,0,.037,.125,.048,.014,.005,.002);
  oval(waist,flex,0,0,0,.142,.142,.103);
  for(let i=0;i<3;i++){
    const y=i*.05-.058;
    shell(waist,i===2?dark:joint,[[y-.019,.13,.098],[y-.012,.142+i*.004,.106],[y+.019,.141+i*.005,.105]]);
  }

  // Tapered rigid thorax, raised clavicle plates and collar.
  shell(chest,edge,[[-.163,.134,.093],[-.109,.164,.11],[.055,.212,.131],[.12,.2,.117],[.16,.101,.088]]);
  shell(chest,skin,[[-.135,.149,.103],[-.109,.174,.121],[-.02,.196,.139],[.056,.222,.148],[.107,.212,.131],[.13,.182,.118],[.166,.103,.088]]);
  shell(chest,flex,[[.137,.106,.085],[.187,.081,.071],[.239,.073,.065]]);
  shell(chest,joint,[[.161,.088,.078],[.176,.09,.08],[.181,.084,.075]]);
  box(chest,dark,0,.051,.147,.009,.091,.004,.002);
  label(chest,num,.082,.058,.149,.083);
  label(chest,num,0,.033,-.15,.159,Math.PI);
  for(const s of [-1,1]) {
    box(chest,dark,s*.145,-.066,.101,.028,.09,.021).rotation.z=-s*.35;
    box(chest,ceramic,s*.105,.111,.122,.104,.011,.012,.003).rotation.z=-s*.09;
  }

  // A continuous tinted face shield between a helmet and a chin guard.
  shell(head,edge,[[-.124,.069,.08,.018],[-.08,.098,.11,.01],[.045,.112,.111],[.101,.084,.085]]);
  shell(head,skin,[[-.012,.109,.108,-.011],[.039,.121,.123,-.003],[.076,.113,.118],
     [.112,.091,.094],[.134,.052,.059],[.139,.023,.032]]);
  shell(head,visor,[[-.058,.087,.092,.031],[-.035,.111,.115,.021],[.016,.12,.127,.014],[.035,.116,.128,.01]],.77);
  shell(head,skin,[[-.136,.051,.064,.041],[-.119,.072,.083,.04],[-.061,.091,.092,.035],[-.045,.089,.09,.033]],.74);
  box(head,trim,0,.008,.141,.101,.006,.004,.002);
  for(const s of [-1,1]){
    for(const [rad,x,mat] of [[.053,.108,edge],[.043,.117,skin],[.023,.123,dark]]) {
      const disk=attach(head,new T.CylinderGeometry(rad,rad,.015,24),mat,s*x,-.005,-.018);
      disk.rotation.z=Math.PI/2;
    }
    for(let k=0;k<3;k++)box(head,edge,s*.078,-.074-k*.011,.086,.009,.005,.022,.002).rotation.y=s*.7;
  }
  for(let k=0;k<2;k++) {
    const s=k?-1:1;
    const [upper,fore,fist]=parts.slice(4+3*k,7+3*k);
    const [thigh,shin,boot]=parts.slice(10+3*k,13+3*k);
    oval(upper,flex,0,.142,0,.079,.08,.079);
    shell(upper,flex,[[-.158,.056,.053],[-.086,.064,.066],[.082,.08,.076],[.163,.067,.064]]);
    shell(upper,skin,[[-.089,.065,.069],[-.067,.076,.079],[.012,.081,.085],[.084,.075,.078]]);
    oval(upper,skin,s*.012,.115,0,.093,.113,.101);
    for(let l=0;l<2;l++) {
      box(upper,ceramic,s*.105,.137-.023*l,0,.006,.011,.072,.003).rotation.x=-.33;
    }
    pivot(fore,0,.135,0,.061,s);
    shell(fore,joint,[[-.142,.053,.051],[-.09,.054,.057],[.073,.071,.072],[.109,.055,.056]]);
    shell(fore,skin,[[-.076,.062,.059],[.012,.075,.074],[.073,.075,.078],[.094,.068,.068]]);
    shell(fore,ceramic,[[-.085,.063,.061],[-.063,.066,.064]]);
    shell(fist,edge,[[.016,.083,.074],[.078,.071,.065],[.119,.06,.059]]);
    shell(fist,dark,[[.03,.085,.08],[.066,.078,.074]]);
    box(fist,skin,0,-.034,0,.177,.159,.169,.059);
    box(fist,flex,0,-.033,-.045,.145,.139,.101,.048);
    oval(fist,dark,-s*.065,-.018,-.036,.043,.07,.045);

    pivot(thigh,0,.205,0,.086,s);
    shell(thigh,flex,[[-.228,.06,.062],[-.144,.071,.072],[.056,.097,.105],[.193,.085,.09]]);
    shell(thigh,skin,[[-.127,.074,.077],[-.096,.084,.091],[.028,.1,.11],[.107,.101,.106],[.14,.089,.087]]);
    shell(thigh,dark,[[.086,.101,.109],[.11,.103,.108],[.136,.091,.095]]);
    box(thigh,dark,s*.092,-.024,.008,.014,.13,.029,.006).rotation.z=-s*.13;
    label(thigh,num,s*.104,.067,.012,.073,s*Math.PI/2);
    pivot(shin,0,.217,0,.073,s);
    box(shin,joint,0,.204,.05,.122,.126,.068,.032);
    shell(shin,flex,[[-.218,.052,.057],[-.091,.057,.065],[.077,.064,.067,-.006],[.177,.056,.058]]);
    shell(shin,skin,[[-.114,.057,.062],[-.074,.064,.074],[.052,.079,.084,-.007],[.13,.074,.074],[.152,.066,.067]]);
    shell(shin,ceramic,[[-.102,.061,.068],[-.079,.064,.074]]);
    shell(shin,joint,[[-.191,.058,.059],[-.159,.06,.063]]);
    oval(boot,flex,0,.025,-.054,.069,.081,.085);
    box(boot,edge,0,-.028,0,.153,.056,.31,.024);
    box(boot,joint,0,.002,.021,.148,.085,.27,.04);
    box(boot,skin,0,.015,.068,.15,.077,.169,.034);
    box(boot,dark,0,.017,-.086,.145,.087,.104,.026);
    for(let n=0;n<3;n++)box(boot,flex,0,.054-n*.004,.019+n*.022,.106,.013,.01,.004);
  }
  return parts;
}

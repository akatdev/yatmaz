// The layer a body stands in: snow, mud and sand keep the prints that the core reports,
// water is a sheet on the floor. Nothing here is physics.
import * as T from 'three';

// As the core counts them (GROUNDS in wasm/src/cast.rs): name, colour, colour of a deep print.
export const GROUNDS=[['Flat floor'],
  ['Snow 20 cm',0xaebccb,0x4f6583],['Deep snow 60 cm',0xaebccb,0x455b79],['Mud 15 cm',0x6d5341,0x33251c],
  ['Sand 10 cm',0xc9ac79,0x7f6641],['Water 40 cm',0x3f8fc4],['Ice',0x9fc8dd],
  ['Water 120 cm',0x3f8fc4],['Water 250 cm',0x3f8fc4],['Snow 130 cm',0xaebccb,0x455b79]];
// Fine cells where it falls, a few wide ones out to the horizon.
const FINE=6,CELL=.05,SIDE=2*FINE/CELL,EDGE=[-24,-10],LINE=[...EDGE,...Array.from({length:SIDE+1},(_,i)=>i*CELL-FINE),10,24],W=LINE.length;

export function createGround(scene){
  const n=W*W,at=new Float32Array(n*3),up=new Float32Array(n*3),ink=new Float32Array(n*3),index=[];
  for(let z=0;z<W;z++)for(let x=0;x<W;x++){
    const i=z*W+x;at[i*3]=LINE[x];at[i*3+2]=LINE[z];
    if(x<W-1&&z<W-1)index.push(i,i+W,i+1,i+1,i+W,i+W+1);
  }
  const shape=new T.BufferGeometry();
  shape.setAttribute('position',new T.BufferAttribute(at,3));
  shape.setAttribute('normal',new T.BufferAttribute(up,3));
  shape.setAttribute('color',new T.BufferAttribute(ink,3));
  shape.setIndex(index);
  const mesh=new T.Mesh(shape,new T.MeshStandardMaterial({vertexColors:true,roughness:.95}));
  mesh.receiveShadow=true;mesh.frustumCulled=false;mesh.visible=false;
  const sheet=new T.Mesh(new T.PlaneGeometry(48,48),new T.MeshStandardMaterial({transparent:true,roughness:.15,depthWrite:false,side:T.DoubleSide}));
  sheet.rotation.x=-Math.PI/2;sheet.visible=false;
  scene.add(mesh,sheet);
  const top=new T.Color(),low=new T.Color(),mix=new T.Color();
  let bed=0;
  const paint=i=>{
    mix.lerpColors(top,low,Math.min(1,-at[i*3+1]/Math.max(.04,-bed*.6))).toArray(ink,i*3);
  };
  const lean=(x,z)=>{
    const i=z*W+x,h=(a,b)=>at[(b*W+a)*3+1],l=Math.max(0,x-1),r=Math.min(W-1,x+1),b=Math.max(0,z-1),f=Math.min(W-1,z+1);
    const nx=(h(l,z)-h(r,z))/(LINE[r]-LINE[l]),nz=(h(x,b)-h(x,f))/(LINE[f]-LINE[b]),k=1/Math.hypot(nx,1,nz);
    up[i*3]=nx*k;up[i*3+1]=k;up[i*3+2]=nz*k;
  };
  const changed=()=>{for(const k of ['position','normal','color'])shape.attributes[k].needsUpdate=true};
  return {
    // A fresh layer with its middle under the body.
    lay(kind,[surface,floor],x,z){
      bed=floor;
      const [,colour,deep]=GROUNDS[kind];
      mesh.visible=bed<0;sheet.visible=!!colour&&!mesh.visible;
      mesh.position.set(x,0,z);sheet.position.set(x,Math.max(.001,surface),z);
      if(sheet.visible){sheet.material.color.set(colour);sheet.material.opacity=surface>0?.45:.3}
      if(!mesh.visible)return;
      // Deep snow lets the buried part of the body shine through.
      mesh.material.transparent=bed<-.5;mesh.material.opacity=bed<-.5?.75:1;mesh.material.needsUpdate=true;
      top.set(colour);low.set(deep);
      for(let i=0;i<n;i++){at[i*3+1]=0;up[i*3]=up[i*3+2]=0;up[i*3+1]=1;paint(i)}
      changed();
    },
    // `prints` holds x, z, height, area and part of every pressed corner until an area of 0.
    press(prints){
      if(!mesh.visible)return;
      const parts=new Map();
      for(let o=0;prints[o+3]>0;o+=5){
        const [x,z,y,area,part]=prints.subarray(o,o+5);
        if(!parts.has(part))parts.set(part,[]);
        parts.get(part).push([x-mesh.position.x,z-mesh.position.z,y,Math.sqrt(area)/2]);
      }
      const moved=new Set();
      // A print is as wide as what lies between the corners that made it.
      for(const p of parts.values())for(let a=0;a<p.length;a++)for(let b=a;b<p.length;b++){
        const [ax,az,ay,ar]=p[a],[bx,bz,by,br]=p[b],r=Math.max(ar,br,.03),dx=bx-ax,dz=bz-az,long=dx*dx+dz*dz;
        const span=(u,v)=>[u,v].map((e,k)=>Math.max(0,Math.min(SIDE,(k?Math.floor:Math.ceil)((e+FINE)/CELL))));
        const [x0,x1]=span(Math.min(ax,bx)-r,Math.max(ax,bx)+r),[z0,z1]=span(Math.min(az,bz)-r,Math.max(az,bz)+r);
        for(let z=z0;z<=z1;z++)for(let x=x0;x<=x1;x++){
          const px=x*CELL-FINE,pz=z*CELL-FINE,t=long?Math.max(0,Math.min(1,((px-ax)*dx+(pz-az)*dz)/long)):0;
          if(Math.hypot(px-ax-dx*t,pz-az-dz*t)>r)continue;
          const i=(z+EDGE.length)*W+x+EDGE.length,y=ay+(by-ay)*t;
          if(y<at[i*3+1]){at[i*3+1]=y;moved.add(i)}
        }
      }
      if(!moved.size)return;
      for(const i of moved){
        paint(i);const x=i%W,z=(i-x)/W;
        lean(x,z);lean(x-1,z);lean(x+1,z);lean(x,z-1);lean(x,z+1);
      }
      changed();
    }
  };
}

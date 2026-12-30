// Fire as it is seen: flames, smoke and sparks around the parts that burn, the light they give
// and what they leave on a body. Everything follows from the take and the moment alone, so it
// can be scrubbed and slowed down like the bodies. What burns, and how much, comes from the core.
import * as T from 'three';

const N=16,RATE=60,MOST=3;
// Front, left, back and right of a part, as `SIDES` in core/src/fire.rs counts them.
const OUT=[[0,0,1],[1,0,0],[0,0,-1],[-1,0,0]];
// Half the length of a part and how thick it is.
const LONG=[.08,.09,.15,.11,.14,.12,.04,.14,.12,.04,.2,.2,.05,.2,.2,.05],THICK=[.12,.13,.13,.1,.05,.045,.04,.05,.045,.04,.075,.06,.045,.075,.06,.045];
export const CHARS=130;
// Particles a second from every side that burns, and how long each of them is seen, in s.
const KINDS=[{rate:1.6,life:2.4},{rate:11,life:.62},{rate:.7,life:1.1}],SMOKE=0,FLAME=1,SPARK=2;
const ROOM=3*64*(5+8+2);

const hash=(a,b)=>{let h=Math.imul(a^0x9e3779b9,0x85ebca6b)^Math.imul(b+0x7f4a7c15,0xc2b2ae35);h=Math.imul(h^h>>>15,0x2c1b3c6d);h^=h>>>13;return (h>>>0)/4294967296};
const NOISE=`
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}
float clouds(vec2 p){return noise(p)*.55+noise(p*2.1+7.)*.3+noise(p*4.3+3.)*.15;}`;
const cover=new T.ShaderMaterial({
  transparent:true,depthWrite:false,
  // Flames add light, smoke takes it away: both in one go, colours already multiplied.
  blending:T.CustomBlending,blendSrc:T.OneFactor,blendDst:T.OneMinusSrcAlphaFactor,blendSrcAlpha:T.OneFactor,blendDstAlpha:T.OneMinusSrcAlphaFactor,
  vertexShader:`
attribute vec3 place;attribute vec4 how;attribute vec2 size;
varying vec2 at;varying vec4 kind;
void main(){
  at=position.xy;kind=how;
  vec4 eye=modelViewMatrix*vec4(place,1.);
  // Flames stand up in the world, however the camera leans.
  vec2 up=normalize((viewMatrix*vec4(0.,1.,0.,0.)).xy+vec2(0.,1e-4)),side=vec2(up.y,-up.x);
  if(how.x!=1.){float a=how.z*6.28+how.y*(how.z-.5)*2.;up=vec2(cos(a),sin(a));side=vec2(up.y,-up.x);}
  eye.xy+=side*at.x*size.x+up*at.y*size.y;
  eye.z+=how.x==1.?.1:.0;
  gl_Position=projectionMatrix*eye;
}`,
  fragmentShader:NOISE+`
varying vec2 at;varying vec4 kind;
void main(){
  float age=kind.y,seed=kind.z*37.,much=kind.w;
  if(kind.x==1.){
    vec2 p=at;
    // Wider at the foot, torn at the tip.
    float n=clouds(vec2(p.x*1.7+seed,p.y*1.3-age*3.2+seed*2.));
    p.x+=(n-.5)*(.55+.5*p.y);
    float wide=.72*sqrt(max(0.,1.-smoothstep(-.75,1.,p.y)))*(1.-smoothstep(.0,.5,-p.y-.5));
    float in_=1.-smoothstep(0.,1.,abs(p.x)/max(wide,.02));
    float f=in_*smoothstep(.12,.62,n+in_*.45-max(0.,p.y)*.25);
    f*=smoothstep(0.,.12,age)*(1.-smoothstep(.45,1.,age))*much;
    float hot=clamp(f*1.5-age*.55,0.,1.);
    vec3 c=mix(vec3(.62,.09,.01),vec3(1.,.42,.06),smoothstep(0.,.4,hot));
    c=mix(c,vec3(1.,.8,.36),smoothstep(.45,1.05,hot));
    gl_FragColor=vec4(c*f*.62,f*.4);
  }else if(kind.x==0.){
    float r=length(at),n=clouds(at*1.6+seed);
    float a=smoothstep(1.,.15,r+(n-.5)*.9)*smoothstep(0.,.18,age)*pow(1.-age,1.4)*.42*much;
    vec3 c=mix(vec3(.34,.24,.18),vec3(.27,.28,.3),smoothstep(0.,.35,age));
    gl_FragColor=vec4(c*a,a);
  }else{
    float a=smoothstep(1.,.2,length(at))*(1.-age)*much;
    gl_FragColor=vec4(vec3(1.,.55,.18)*a,0.);
  }
}`});
function glowTexture(){
  const c=document.createElement('canvas');c.width=c.height=128;
  const g=c.getContext('2d'),r=g.createRadialGradient(64,64,0,64,64,64);
  r.addColorStop(0,'rgba(255,150,60,1)');r.addColorStop(.35,'rgba(230,100,30,.45)');r.addColorStop(1,'rgba(180,60,10,0)');
  g.fillStyle=r;g.fillRect(0,0,128,128);return new T.CanvasTexture(c);
}
export const heatOf=f=>f.subarray(64,128),flameOf=f=>f.subarray(0,64);

export function createFire(root){
  const geo=new T.InstancedBufferGeometry();
  geo.setAttribute('position',new T.Float32BufferAttribute([-1,-1,0,1,-1,0,1,1,0,-1,1,0],3));geo.setIndex([0,1,2,0,2,3]);
  const place=new T.InstancedBufferAttribute(new Float32Array(ROOM*3),3),how=new T.InstancedBufferAttribute(new Float32Array(ROOM*4),4),size=new T.InstancedBufferAttribute(new Float32Array(ROOM*2),2);
  for(const [k,a] of Object.entries({place,how,size}))geo.setAttribute(k,a.setUsage(T.DynamicDrawUsage));
  const puffs=new T.Mesh(geo,cover);puffs.frustumCulled=false;puffs.renderOrder=3;
  const texture=glowTexture();
  const lights=Array.from({length:MOST},()=>new T.PointLight(0xff8a3a,0,6,1.7));
  const glows=lights.map(()=>{const m=new T.Mesh(new T.PlaneGeometry(1,1),new T.MeshBasicMaterial({map:texture,transparent:true,blending:T.AdditiveBlending,depthWrite:false,toneMapped:false}));m.rotation.x=-Math.PI/2;m.position.y=.004;return m});
  const all=new T.Group();all.add(puffs,...lights,...glows);root.add(all);
  const p=new T.Vector3(),now=new T.Vector3(),q=new T.Quaternion(),o=new T.Vector3();
  let n=0;
  const put=(kind,age,seed,much,w,h)=>{
    if(n>=ROOM)return;
    place.setXYZ(n,p.x,p.y,p.z);how.setXYZW(n,kind,age,seed,much);size.setXY(n,w,h);n++;
  };
  // A place on side `s` of part `k` in frame `i`, `a` and `b` say where on it.
  const spot=(to,pose,k,s,a,b)=>{
    const [x,,z]=OUT[s],w=THICK[k]*.8,c=(b-.5)*1.5;
    q.fromArray(pose,k*7+3);
    return to.set((x*Math.cos(c)-z*Math.sin(c))*w,(a*2-1)*LONG[k],(z*Math.cos(c)+x*Math.sin(c))*w).applyQuaternion(q).add(o.fromArray(pose,k*7));
  };
  return {
    away(){all.visible=false},
    draw(tracks,time){
      all.visible=true;n=0;
      const secs=time/RATE;
      for(const kind of [SMOKE,FLAME,SPARK]){
        const {rate,life}=KINDS[kind];
        tracks.forEach((t,who)=>{
          if(who>=MOST)return;
          const last=t.poses.length-1,i=Math.min(last,Math.floor(time)),pose=t.poses[i];
          for(let j=0;j<64;j++){
            const k=j>>2,s=j&3,phase=hash(j,who);
            for(let b=Math.ceil((secs-life)*rate-phase);b<=secs*rate-phase;b++){
              const born=(b+phase)/rate,f=Math.floor(born*RATE);
              if(f<0||f>last)continue;
              const fire=t.extra[f].fire,flame=fire?.[j]||0;
              if(flame<.03)continue;
              const age=(secs-born)/life,id=b*64+j+who*7919,a=hash(id,1),c=hash(id,2),e=hash(id,3),old=secs-born;
              if(kind===SPARK&&e>flame*.8)continue;
              // A small flame licks, many together stand high.
              // The more there are, the less each of them may hide the body.
              const big=.45+.55*Math.sqrt(fire[128]),wide=k>9||k>3&&k<10?.8:1;
              spot(p,t.poses[f],k,s,a,c);
              if(kind===FLAME){
                // The foot of a flame stays where it burns.
                spot(now,pose,k,s,a,c);p.lerp(now,Math.max(0,1-age*.8));
                p.y+=old*(.35+.9*big)+old*old*.9;
                const w=(.075+.06*c)*wide*(.5+.6*flame)*(1-.25*age)*(.7+.5*big);
                p.x+=Math.sin(born*9+e*6)*.05*age;p.z+=Math.cos(born*8+a*6)*.05*age;
                const h=w*(1.5+1.1*big*(.6+.8*e));
                // It stands on the floor and does not reach into it.
                p.y=Math.max(p.y,h*.8);put(kind,age,e,Math.min(1,.35+flame)*(1-.5*fire[128]),w,h);
              }else if(kind===SMOKE){
                p.y+=.25+old*(.75+.5*big)-old*old*.06;p.x+=Math.sin(e*9+old*1.4)*.13*old;p.z+=Math.cos(a*9+old*1.2)*.13*old;
                const w=(.1+.2*old)*(.7+.6*c);put(kind,age,e,flame*(.5+.5*big),w,w);
              }else{
                p.y+=old*(1.1+.8*a)-old*old*.2;p.x+=Math.sin(e*40+old*5)*.16*old;p.z+=Math.cos(a*40+old*4)*.16*old;
                put(kind,age,e,1,.007,.007);
              }
            }
          }
        });
      }
      geo.instanceCount=n;puffs.visible=n>0;for(const a of [place,how,size]){a.clearUpdateRanges();a.addUpdateRange(0,n*a.itemSize);a.needsUpdate=true}
      lights.forEach((l,who)=>{
        const t=tracks[who],i=t&&Math.min(t.poses.length-1,Math.floor(time)),fire=t?.extra[i].fire;
        let sum=0;now.set(0,0,0);
        if(fire)for(let j=0;j<64;j++)if(fire[j]>0){sum+=fire[j];now.addScaledVector(o.fromArray(t.poses[i],(j>>2)*7),fire[j])}
        const on=Math.min(1,Math.sqrt(sum/20)),flicker=.82+.12*Math.sin(secs*23+who*2)+.08*Math.sin(secs*37+1+who)+.06*Math.sin(secs*11.3);
        l.intensity=on*flicker*5.5;
        glows[who].visible=on>0;
        if(!on)return;
        now.multiplyScalar(1/sum);l.position.copy(now);l.position.y+=.35;
        glows[who].position.x=now.x;glows[who].position.z=now.z;glows[who].scale.setScalar(1.7+1.7*on);glows[who].material.opacity=on*flicker*.42/(1+now.y*.5);
      });
    }
  };
}

// Burnt cloth on whatever a body is drawn with: black where the heat got through, glowing at
// the edge while it burns. Looked up per pixel from the sixteen parts.
const PARTS=`
uniform vec3 fAt[16];uniform vec4 fTurn[16];uniform vec4 fHeat[16];uniform vec4 fFlame[16];uniform float fLong[16];uniform float fThick[16];
varying vec3 fWhere;`;
export function createChar(){
  const u={fAt:{value:Array.from({length:N},()=>new T.Vector3())},fTurn:{value:Array.from({length:N},()=>new T.Vector4())},fHeat:{value:Array.from({length:N},()=>new T.Vector4())},
    fFlame:{value:Array.from({length:N},()=>new T.Vector4())},fLong:{value:LONG},fThick:{value:THICK}};
  const done=new WeakSet();
  const patch=m=>{
    if(done.has(m)||!m.isMeshStandardMaterial)return;
    done.add(m);
    m.onBeforeCompile=s=>{
      Object.assign(s.uniforms,u);
      s.vertexShader=s.vertexShader.replace('#include <common>','#include <common>\nvarying vec3 fWhere;')
        .replace('#include <project_vertex>','#include <project_vertex>\nfWhere=(modelMatrix*vec4(transformed,1.)).xyz;');
      s.fragmentShader=s.fragmentShader.replace('#include <common>','#include <common>'+PARTS+NOISE+`
vec2 burnt(out vec3 local){
  vec4 sum=vec4(0.);float all=0.,best=1e9;
  for(int i=0;i<16;i++){
    vec3 d=fWhere-fAt[i];vec4 q=vec4(-fTurn[i].xyz,fTurn[i].w);
    d+=2.*cross(q.xyz,cross(q.xyz,d)+q.w*d);
    float y=max(0.,abs(d.y)-fLong[i]),r=length(vec3(d.x,y,d.z))/fThick[i];
    float w=exp(-r*r*2.2);vec2 o=normalize(d.xz+1e-4);
    vec4 s=pow(max(vec4(o.y,o.x,-o.y,-o.x),0.),vec4(1.6));s/=dot(s,vec4(1.));
    sum.x+=w*dot(s,fHeat[i]);sum.y+=w*dot(s,fFlame[i]);all+=w;
    if(r<best){best=r;local=d;}
  }
  return sum.xy/max(all,1e-5);
}`).replace('#include <color_fragment>',`#include <color_fragment>
vec3 fLocal;vec2 fire=burnt(fLocal);
float fN=clouds(vec2(fLocal.x+fLocal.z*1.3,fLocal.y)*26.),fSoot=smoothstep(.1,.9,fire.x*1.35+(fN-.5)*.7*step(.001,fire.x));
diffuseColor.rgb=mix(diffuseColor.rgb,mix(vec3(.11,.055,.03),vec3(.012,.011,.011),smoothstep(.3,1.,fSoot)),fSoot);`)
        .replace('#include <roughnessmap_fragment>','#include <roughnessmap_fragment>\nroughnessFactor=mix(roughnessFactor,.95,fSoot);')
        .replace('#include <metalnessmap_fragment>','#include <metalnessmap_fragment>\nmetalnessFactor*=1.-fSoot;')
        .replace('#include <emissivemap_fragment>','#include <emissivemap_fragment>\ntotalEmissiveRadiance+=vec3(1.,.27,.03)*fire.y*(.25+1.3*smoothstep(.55,.8,fN)*fSoot);');
    };
    m.customProgramCacheKey=()=>'burnt';m.needsUpdate=true;
  };
  return {
    // `root` is what is drawn now, `fire` and the pose in the axes of the world.
    on(root,at,turn,fire){
      root.traverse(o=>{if(o.isMesh)[].concat(o.material).forEach(patch)});
      at.forEach((p,k)=>{
        u.fAt.value[k].copy(p);u.fTurn.value[k].copy(turn[k]);
        // Black from about 14 J/cm2 on, cloth chars before the skin does.
        if(fire){u.fHeat.value[k].fromArray(fire,64+k*4).divideScalar(14);u.fHeat.value[k].clampScalar(0,1);u.fFlame.value[k].fromArray(fire,k*4)}
        else{u.fHeat.value[k].set(0,0,0,0);u.fFlame.value[k].set(0,0,0,0)}
      });
    }
  };
}

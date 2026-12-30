// The free camera shared by the test pages. Drag turns, the right button, Shift
// or two fingers move, the wheel or a pinch zooms, a double click resets.
import * as T from 'three';
const HALF=Math.tan(T.MathUtils.degToRad(15.5));
export const FOV=31;
export const VIEWS={side:[0,.028],three:[-.75,.12],cross:[.8,.12],front:[-1.45,.028],back:[Math.PI/2,.028],top:[0,1.54]};
export function createEye(canvas,camera,{changed,freed,tapped}){
  const touch=new Map();
  let scale=.01,moved=0;
  const eye={
    yaw:0,pitch:0,zoom:1,pan:new T.Vector3(),view:'side',
    look(view){
      if(VIEWS[view])eye.view=view;
      [eye.yaw,eye.pitch]=VIEWS[eye.view];
      eye.zoom=1;eye.pan.set(0,0,0);changed();
    },
    // Distance at which `span` metres fit across a panel of this aspect ratio.
    reach:(span,aspect)=>span/HALF/aspect/2,
    // Puts the camera and returns the point it looks at and its distance.
    place(home,dist,height){
      dist/=eye.zoom;
      const focus=home.clone().add(eye.pan);
      camera.position.setFromSphericalCoords(dist,Math.PI/2-eye.pitch,eye.yaw).add(focus);
      camera.position.y=Math.max(.03,camera.position.y);
      camera.lookAt(focus);camera.updateProjectionMatrix();camera.updateMatrixWorld();
      scale=2*dist*HALF/height;
      return {focus,dist};
    }
  };
  const free=()=>{freed();changed()};
  const zoom=f=>{eye.zoom=T.MathUtils.clamp(eye.zoom*f,.35,7);free()};
  const slide=(dx,dy)=>{
    const right=new T.Vector3().setFromMatrixColumn(camera.matrixWorld,0),up=new T.Vector3().setFromMatrixColumn(camera.matrixWorld,1);
    eye.pan.addScaledVector(right,-dx*scale).addScaledVector(up,dy*scale).clampLength(0,8);
    eye.pan.y=Math.max(-.8,eye.pan.y);free();
  };
  canvas.oncontextmenu=e=>e.preventDefault();
  canvas.onpointerdown=e=>{canvas.setPointerCapture(e.pointerId);touch.set(e.pointerId,[e.clientX,e.clientY]);moved=0};
  canvas.onpointerup=e=>{if(moved<4&&touch.size===1&&e.button===0&&!e.shiftKey)tapped?.(e)};
  canvas.onlostpointercapture=e=>touch.delete(e.pointerId);
  canvas.onpointermove=e=>{
    const old=touch.get(e.pointerId);
    if(!old)return;
    const dx=e.clientX-old[0],dy=e.clientY-old[1];
    if(!dx&&!dy)return;
    moved+=Math.abs(dx)+Math.abs(dy);
    // A tap that trembles must not turn the view.
    if(tapped&&moved<4)return;
    const other=[...touch].find(([id])=>id!==e.pointerId)?.[1];
    touch.set(e.pointerId,[e.clientX,e.clientY]);
    if(other){
      const gap=p=>Math.max(20,Math.hypot(p[0]-other[0],p[1]-other[1]));
      zoom(gap([e.clientX,e.clientY])/gap(old));slide(dx/2,dy/2);
    }else if(e.buttons&2||e.buttons&4||e.shiftKey)slide(dx,dy);
    else{
      eye.yaw-=dx*.007;eye.pitch=T.MathUtils.clamp(eye.pitch+dy*.007,-.12,1.54);free();
    }
  };
  canvas.addEventListener('wheel',e=>{
    e.preventDefault();
    zoom(Math.exp(-e.deltaY*(e.deltaMode?18:1)*(e.ctrlKey?.01:.0016)));
  },{passive:false});
  canvas.ondblclick=()=>eye.look();
  return eye;
}

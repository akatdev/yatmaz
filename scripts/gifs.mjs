// Records the looping pictures of the README: docs/media/*.gif. Needs ffmpeg.
// Run it again when a motion has changed.   node scripts/gifs.mjs [name …]
import {chromium} from 'playwright';
import {serve} from './serve.mjs';
import {once} from 'node:events';
import {execFileSync} from 'node:child_process';
import {mkdir,mkdtemp,rm,stat} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {existsSync} from 'node:fs';
// 20 pictures a second: three steps of the physics each, and an exact delay in a GIF.
const FPS=20,out='docs/media';
// `from`, `to`: seconds of the scenario. `size`: of the GIF. `zoom`, `lift`, `side`: framing, the
// last two raise the camera and move it to the right, in metres. `names`: what stands above the
// bodies, without them nothing does.
// `ground`: another ground (grounds.js) for all bodies.
const GIFS={
  'getting-up':{id:'getup',from:-.3,to:5.4,size:[640,310],zoom:.93,side:.16,names:['Normal','Old','Drunk']},
  network:{id:'network',from:-.3,to:9.2,size:[640,360],zoom:1.05,lift:-.07,ground:1,names:['Neural network','Hand-written']},
  pile:{id:'under-180',from:-.3,to:9,size:[400,250],zoom:1.3,lift:-.04},
  rail:{id:'side-rail',from:-.3,to:3.9,size:[400,250],zoom:1.1,names:['Normal','Old','Drunk']},
  walking:{id:'walking',from:2.5,to:7.5,size:[400,250],zoom:1.2,side:-.18,names:['Normal','Old','110 kg fat']},
  ground:{id:'ground',from:-.3,to:8.5,size:[400,215],zoom:.98,lift:-.1,side:-.17,names:['Snow','Mud','Water']},
  five:{id:'domino',from:-.3,to:7.2,size:[640,320],zoom:1.1},
  trip:{id:'trip',from:.6,to:8.6,size:[400,250],zoom:1.1},
  train:{id:'train-brake',from:-.3,to:5,size:[400,250],zoom:1.1,names:['Normal','Old','Drunk']},
  swimming:{id:'swimming',from:-.3,to:6,size:[400,215],zoom:.98,names:['Deep snow','Water to the chest','Deep water']},
  club:{id:'club-swing',from:.2,to:4.6,size:[400,250],zoom:1.1},
  duel:{id:'duel',from:-.3,to:4.7,size:[400,250],zoom:1.1},
  leg:{id:'limp',from:2.2,to:9.2,size:[400,250],zoom:.95},
  heart:{id:'heart',from:0,to:8,size:[400,250],zoom:.95},
  fire:{id:'run-or-roll',from:1.5,to:8.5,size:[400,250],zoom:.88,side:.45}
};
const only=process.argv.slice(2);
await mkdir(out,{recursive:true});
const server=serve().listen(0,'127.0.0.1');await once(server,'listening');
const browser=await chromium.launch({executablePath:process.env.CHROMIUM,channel:existsSync('/Applications/Google Chrome.app')?'chrome':undefined,args:['--enable-unsafe-swiftshader']});
try{
  for(const [name,g] of Object.entries(GIFS).filter(([name])=>!only.length||only.includes(name))){
    const [width,height]=g.size,raw=await mkdtemp(`${tmpdir()}/gif-${name}-`);
    // Drawn at twice the size and scaled down, for smooth edges.
    const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:2});
    page.on('pageerror',e=>{throw e});
    await page.addInitScript(quiet=>addEventListener('DOMContentLoaded',()=>{
      document.body.classList.add('bare',...(quiet?['mute']:[]));
      // Only the names, without what the bodies are doing.
      document.head.append(Object.assign(document.createElement('style'),{textContent:'#caption,.who b,.who em,.who i,.who span{display:none!important}.who{padding:6px 4px!important;text-align:center}.who h2{font-size:'+(innerWidth>500?19:14)+'px!important}'}));
    }),!g.names);
    await page.route('**/fonts.g*/**',r=>r.abort());
    await page.goto(`http://127.0.0.1:${server.address().port}/`);await page.waitForFunction(()=>window.lab?.ready());
    await page.evaluate(async g=>{
      if(g.ground!==undefined)for(const b of lab.ALL.find(s=>s.id===g.id).bodies)b.ground=g.ground;
      await lab.start(g.id);
      const {eye}=lab.stage,s=g.side||0;eye.zoom=g.zoom;eye.pan.set(s*Math.cos(eye.yaw),g.lift||0,-s*Math.sin(eye.yaw));
      g.names?.forEach((name,k)=>{document.querySelectorAll('.who h2')[k].textContent=name});
    },g);
    const frames=Math.round((g.to-g.from)*FPS);
    for(let i=0;i<frames;i++){
      await page.evaluate(s=>lab.at(s),g.from+i/FPS);
      await page.screenshot({path:`${raw}/${String(i).padStart(4,'0')}.png`});
    }
    await page.close();
    const file=`${out}/${name}.gif`;
    execFileSync('ffmpeg',['-v','error','-y','-framerate',String(FPS),'-i',`${raw}/%04d.png`,'-vf',
      `scale=${width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle`,'-loop','0',file]);
    await rm(raw,{recursive:true});
    console.log(`${file}  ${(frames/FPS).toFixed(1)} s  ${((await stat(file)).size/1e6).toFixed(2)} MB`);
  }
}finally{await browser.close();server.close()}

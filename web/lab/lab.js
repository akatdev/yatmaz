// The laboratory page: one list, one stage and one player for every scenario.
import {load,network} from '../core.js';
import {MODELS} from '../bodies.js';
import {GROUNDS} from '../grounds.js';
import {GROUPS,PICKS,HARM,FREE,TOOLS,THINGS,ALL,WHO,WAYS,NET,LIKE,BARS,SIDES,PATHS,SPOTS,VITALS,BLOWS,WEAPONS,HELD,FIRES,PANICS} from './scenarios.js';
import {sign} from './signs.js';
import {open,Cast,Crowd,blows,strikes,lights,Bench,series,METRICS,STATE,PART,STRUCK,INKS,RATE} from './source.js';
import {createStage} from './stage.js';

const $=id=>document.getElementById(id);
const num=(v,d=0)=>v.toFixed(d).replace(/^-(0(\.0+)?)$/,'$1');
const el=(tag,props={},...kids)=>{const e=Object.assign(document.createElement(tag),props);e.append(...kids);return e};
// Safari drops a click when the words under the pointer were written anew.
const write=(e,text)=>{if(e.textContent!==text)e.textContent=text};
const keep=(key,value)=>{try{if(value===undefined)return localStorage.getItem(key);localStorage.setItem(key,value)}catch{}};
const typing=e=>e.altKey||e.metaKey||e.ctrlKey||e.target.matches('select,input')||e.key===' '&&e.target.matches('button,a');

// What is on: the scenario as chosen, its options as changed since, and the take.
let scene,now,take=null,pos=0,playing=false,rate=1,dirty=true,wanted=null,side=null,opened=0;
const show={model:MODELS[keep('yatmaz-model')]?keep('yatmaz-model'):'dummy',trail:false};
let metric='com',joint=11;
const MOMENT=[1,.5,.25,.1];
// How hard a tap pushes somebody in a crowd, in N s.
const TOUCH=60;

const stage=createStage($('stage'),{changed(){dirty=true},freed(){$('view').value='free'},
  tapped({id,part,at,look}){
    if(now.src==='bench')act({type:'touch',part,dir:stage.away(),power:now.power??60});
    if(now.src!=='crowd')return;
    if(now.how==='free')use(id,part,at,look);
    else if(now.how==='blow'){now.place=[[part,at,id]];actions();act(...blows(now))}
    else if(now.how==='hold'){
      if(now.brings||id===0)return;
      now.place=[[part,at,id]];actions();act({type:'aim',id:0,who:id,part},{type:'shoot',id:0,wait:3});
    }
    else if(now.how==='weapon'){
      const old=strikes(now).find(e=>e.id===id);now.angle=beside(now.angle);
      now.place=[[part,at,id,look]];actions();act(...strikes(now).map(e=>({...e,old})));
    }
    else if(now.how==='burn')act({type:'ignite',id,part});
    // Without a dial for it, away from whoever looks.
    else{const [x,,z]=stage.away();act({type:'blow',id,part,at,angle:Math.atan2(z,x)*180/Math.PI,power:TOUCH,seconds:BLOWS.shove[1]})}
  }});
// The way a weapon comes from: the chosen one if that is on this side of the body, or else a
// little beside whoever looks, so that the weapon does not hide the place.
function beside(angle){
  const seen=away(),off=a=>Math.abs((a-seen+540)%360-180);
  return off(angle)>65?SIDES.map((_,k)=>k*45).sort((a,b)=>Math.abs(off(a)-40)-Math.abs(off(b)-40))[0]:angle;
}
const away=()=>{const [x,,z]=stage.away();return Math.atan2(z,x)*180/Math.PI};
// `Build your own`: what the chosen tool does where the body is touched.
function use(id,part,at,look){
  const {tool}=now,i=take?frameNow():0;
  if(tool==='hit')act({type:'blow',id,part,at,angle:away(),power:now.power,seconds:BLOWS[now.blow][1]});
  else if(tool==='weapon')act(...strikes({...now,power:1,angle:beside(now.angle),place:[[part,at,id,look]]}));
  else if(tool==='fire')act({type:'rolls',on:now.reacts==='roll'},{type:'ignite',id,part});
  else if(tool==='walk')act({type:'walk',id,angle:now.angle,power:take.walking(i,id)?0:now.speed});
  else if(id!==now.shooter){
    // The first time it has to take the weapon and raise it.
    const by=now.shooter,has=take.tracks[by].extra[Math.min(i,take.length-1)].held?.[0]===1&&take.last(i,'arm')?.weapon===now.held;
    act(...(has?[]:[{type:'arm',id:by,weapon:now.held}]),{type:'aim',id:by,who:id,part},{type:'shoot',id:by,wait:has?3:45});
  }
}
const look=view=>{stage.eye.look(view);$('view').value=stage.eye.view};

// ---- the list
const card=s=>{
  const a=el('a',{href:'#'+s.id},el('img',{src:`lab/thumbs/${s.id}.jpg`,alt:'',loading:'lazy',width:84,height:54}),el('span',{textContent:s.name}));
  a.dataset.id=s.id;return a;
};
function list(){
  $('groups').replaceChildren(...[['Our picks',PICKS.map(id=>ALL.find(s=>s.id===id))],...GROUPS].map(([name,all])=>el('section',{},...(name===HARM?[el('p',{className:'part',textContent:'Weapons, wounds and fire'})]:[]),el('details',{},el('summary',{innerHTML:sign(name)},el('h2',{textContent:name}),el('small',{textContent:all.length})),el('div',{},...all.map(card))))));
  mark();
}
function mark(){
  for(const a of document.querySelectorAll('#list a')){
    const on=a.hash.slice(1)===scene?.id;
    if(on)a.setAttribute('aria-current','page');else a.removeAttribute('aria-current');
  }
}
const listing=on=>{document.body.classList.toggle('listing',on);if(on)$('close').focus()};

// ---- one scenario
const alive=()=>now.src==='live'||now.src==='crowd';
const clone=s=>({...s,bodies:s.bodies?.map(b=>({...b}))});
async function start(s,{fresh=true}={}){
  if(fresh){
    scene=s;now=clone(s);wanted=null;rate=1;
    $('name').textContent=s.name;$('look').textContent=s.look;document.title=s.name+' · Yatmaz';
    look(s.view||'three');mark();
    // Chosen from the picks it stays there, otherwise its own group opens.
    const all=[...document.querySelectorAll('#groups a[aria-current]')],here=all.find(a=>a.closest('details').open)||all[0];if(here)here.closest('details').open=true;
    here?.scrollIntoView({block:'nearest'});
    // The joints are what the bench is for, and building begins with the choices.
    side=s===FREE&&innerWidth>1000?'build':side==='build'?null:side;
    if(s.src==='bench'&&innerWidth>1000)side='about';
  }
  const mine=++opened;
  playing=false;take=null;$('loading').hidden=false;$('loading').textContent='Preparing the bodies…';$('after').hidden=true;
  $('change').hidden=!alive();
  actions();panel();
  let next;
  try{
    // Let the words appear before the physics takes the thread.
    await new Promise(done=>{const t=setTimeout(done,60);requestAnimationFrame(()=>setTimeout(()=>{clearTimeout(t);done()}))});
    if(now.src==='live')next=mine===opened&&new Cast(now);
    else if(now.src==='crowd')next=mine===opened&&new Crowd(now);
    else next=mine===opened&&new Bench(now);
  }catch(e){
    if(mine===opened){$('loading').textContent='This scenario did not open. Reload the page or choose another one.';console.error(e)}
    return;
  }
  if(mine!==opened)return;
  take=next;pos=0;playing=!document.body.classList.contains('bare');
  $('loading').hidden=true;$('track').style.setProperty('--rows',take.tracks.length);
  stage.set(take);labels();panel();dirty=true;
}
const again=()=>start(scene,{fresh:false});
function labels(){
  $('labels').className=take.tracks.length>3?'many':'';
  $('labels').replaceChildren(...take.tracks.map(t=>{
    const box=el('div',{className:'who'},el('h2',{textContent:t.name}),el('b'),el('em'),...(take.armed||take.fiery?[el('i',{className:'hurt'}),...(take.tracks.length<2?[figure()]:[])]:[]));
    box.style.setProperty('--who',t.ink);return box;
  }),...(take.together?[]:take.tracks.slice(1).map(()=>el('div',{className:'rule'}))));
}

// The body seen from behind, so its left is on the left, with every part as red as it is hurt.
const SHAPE=[[20,40,16,9],[21,31,14,9],[17,18,22,13],[22,3,12,13],[10,19,6,13],[9,33,5,12],[9,46,5,5],[40,19,6,13],[42,33,5,12],[42,46,5,5],[19,50,8,18],[20,69,6,16],[17,86,9,5],[29,50,8,18],[30,69,6,16],[30,86,9,5]];
function figure(){
  const box=el('span',{className:'figure'}),bars=el('span',{className:'bars'},...['Blood','Awake','Oxygen'].map(name=>el('span',{},name,el('i',{},el('u')))));
  box.innerHTML=`<svg viewBox="6 0 44 94" aria-hidden="true">${SHAPE.map(([x,y,w,h],k)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${k===3?6:2.6}"/>`).join('')}</svg>`;box.append(bars);return box;
}
const sound=[76,90,107],bad=[255,64,48];
function hurt(box,h,fire,burnt){
  const worst=h.subarray(0,16).reduce((a,v,k)=>v>h[a]?k:a,0),limp=Math.max(h[18],h[19]);
  const organs=ORGAN.filter(([bit])=>h[24]&1<<bit).map(([,name])=>name),neck=worst===3&&h[24]&48&&!(h[24]&1);
  write(box.children[3],h[worst]<.01||burnt&&h[worst]<.05?burnt:[burnt,`${neck?'Neck':PLACE[worst]} ${num(h[worst]*100)}% hurt`,...organs,h[17]*h[20]>=50&&`${num(h[17]*h[20]/1000,1)} litres of blood lost`,h[21]>4&&`${num(h[21])} ml a second`,!(h[24]&2)&&(limp>.8?'leg gives way':limp>.15&&'limps')].filter(Boolean).join(' · '));
  if(!box.children[4])return;
  const [svg,bars]=box.children[4].children;
  [1-h[17],h[22],h[23]].forEach((v,k)=>{const u=bars.children[k].querySelector('u'),w=Math.round(v*100)+'%';if(u.style.width!==w){u.style.width=w;u.className=v<.6?'low':''}});
  [...svg.children].forEach((r,k)=>{const f=Math.min(1,fire?[0,1,2,3].reduce((a,s)=>a+Math.min(1,fire[64+k*4+s]/25)/4,0):h[k]*1.15),c=`rgb(${sound.map((s,a)=>Math.round(s+(bad[a]-s)*f))})`;if(r.style.fill!==c)r.style.fill=c});
}
// How it burns, in words.
function scorched({fire,health}){
  const [alight,blistered,deep,turns]=fire.subarray(128),pct=v=>num(v*100)+'%';
  return [alight>.005?`${pct(alight)} of the clothes on fire`:fire[132]>.1&&'out',blistered>.005&&`${pct(blistered)} of the skin burnt`,deep>.005&&`${pct(deep)} deep`,turns>=1&&`${num(turns,1)} turns rolled`,health[23]<.8&&'choking on smoke'].filter(Boolean).join(' · ');
}
// The bits of `Organ` in core/src/vital.rs.
const ORGAN=[[0,'brain hit'],[1,'spine cut'],[2,'heart hit'],[3,'aorta cut'],[4,'carotid artery cut'],[5,'windpipe cut'],[6,'lung pierced'],[7,'liver, spleen or kidney'],[8,'femoral artery cut'],[9,'artery of arm or knee cut']];
const PLACE=['Hips','Belly','Chest','Head','Left upper arm','Left forearm','Left hand','Right upper arm','Right forearm','Right hand','Left thigh','Left shin','Left foot','Right thigh','Right shin','Right foot'];

// ---- doing something, now or in the past
const frameNow=()=>Math.floor(pos+1e-4);
function act(...events){
  if(!take?.live)return;
  take.act(Math.min(frameNow(),take.length-1),...events);
  pos=Math.min(pos,take.length-1);wanted=null;playing=true;$('after').hidden=true;stage.set(take);dirty=true;
}
const KIND={rise:['From the start','Get up'],burn:['Burn from the start','Set alight again'],hold:['From the start','Shoot again'],weapon:['Strike from the start','Strike again'],blow:['Strike from the start','Strike again'],push:['Push from the start','Push again'],brake:['Brake from the start','Brake again'],walk:['Walk from the start','Stop']};
function push(){
  // Started without its plan: this is where the plan begins.
  if(now.calm&&take?.plan&&!take.events.some(e=>e.plan&&e.type!=='aim')){const all=take.plan.filter(e=>e.type!=='aim'),first=Math.min(...all.map(e=>e.t));act(...all.map(({t,plan,...e})=>({...e,wait:t-first})));return}
  if(now.src==='crowd')act(...now.how==='burn'?lights(now):now.how==='hold'?shots():now.how==='weapon'?strikes(now):now.how==='blow'?blows(now):[{type:'push',id:0,angle:now.angle,power:now.power}]);
  else if(now.how==='rise')act({type:'rise'});
  else if(now.how==='walk'&&take.walking(take.length?frameNow():0))act({type:'walk',angle:now.angle,power:0});
  else act({type:now.how,angle:now.angle,power:now.power});
}
// While they walk a new speed or way counts at once.
const turned=()=>{dirty=true;if(now.src==='live'&&now.how==='walk'&&take?.walking(frameNow()))act({type:'walk',angle:now.angle,power:now.power});dirty=true};
// Whoever holds something and still aims uses it once more.
const shots=()=>(now.brings||[0]).map((_,id)=>({type:'shoot',id}));
const LIMIT={weapon:[.5,1.5,.1],blow:[5,150,5],push:[10,165,5],brake:[.25,4,.25],walk:[.3,1.4,.1]},UNIT={blow:' N·s',push:' N·s',brake:' m/s²',walk:' m/s'};
const strong=()=>now.how==='weapon'?`${num(now.power*100)}%`:num(now.power,now.how==='push'||now.how==='blow'?0:now.how==='brake'?2:1)+UNIT[now.how];

function pick(label,items,value,click){
  const box=el('div',{className:'pick',role:'group',ariaLabel:label},...items.map(([key,text])=>{
    const b=el('button',{textContent:text,onclick(){for(const o of box.children)o.setAttribute('aria-pressed',o===b);click(key);b.blur()}});
    b.setAttribute('aria-pressed',key===value);return b;
  }));
  return box;
}
function select(id,items,value,change){
  const s=el('select',{id,onchange(){change(s.value);s.blur()}},...items.map(([key,text])=>new Option(text,key)));
  s.value=value;return s;
}
function slider([min,max,step],value,name,write){
  const out=el('output',{id:'force'}),title=el('span',{},el('span',{id:'way',textContent:name}),out),input=el('input',{type:'range',id:'power',min,max,step,value,ariaLabel:'Strength'});
  const text=()=>{out.textContent=write()};
  return {box:el('div',{className:'force'},title,input),input,text};
}
// The row under the player: whatever this kind of scenario lets you do.
function dialOf(names,set){
  const dial=el('fieldset',{id:'from',ariaLabel:'Side'});
  dial.innerHTML='<svg viewBox="0 0 40 40"><rect x="3" y="16" width="34" height="11" rx="5.5"/><circle cx="20" cy="20" r="8.5" fill="#e6ecf4"/><path d="M15.5 11.5 20 5l4.5 6.5z" fill="#e6ecf4"/></svg>';
  dial.append(...names.map((name,k)=>{
    const a=k*Math.PI/4,input=el('input',{type:'radio',name:'from',value:k*45,ariaLabel:name,checked:now.angle===k*45,onchange(){now.angle=k*45;set(name)}});
    const l=el('label',{title:name},input,el('i'));l.style.cssText=`--x:${Math.sin(a).toFixed(3)};--y:${(-Math.cos(a)).toFixed(3)}`;return l;
  }));
  return dial;
}
// Everything there is to do in `Build your own`. A touch does it.
function tools(){
  const {tool}=now,opts=el('div',{className:'row'}),set=(key,v)=>{now[key]=v};
  const strength=(key,limit,name,write)=>{const s=slider(limit,now[key],name,()=>write(now[key]));s.text();s.input.oninput=()=>{now[key]=Number(s.input.value);s.text()};return s.box};
  const arms=(key,all)=>{const p=pick('Weapon',all.map(k=>[k,WEAPONS[k][0]]),now[key],v=>set(key,v));p.classList.add('arms');return p};
  const say=text=>el('div',{className:'hint',textContent:text});
  if(tool==='hit')opts.append(pick('Kind of blow',Object.entries(BLOWS).map(([k,[name]])=>[k,name]).reverse(),now.blow,v=>set('blow',v)),strength('power',[10,165,5],'Strength',v=>v+' N·s'),say('Touch a body. It is hit there, away from you.'));
  else if(tool==='weapon')opts.append(arms('weapon',WEAPONS.map((_,k)=>k)),say('Touch a body to shoot or strike it there.'));
  else if(tool==='armed'){
    const who=select('shooter',now.bodies.map((b,i)=>[i,`${i+1}. ${b.name}`]),now.shooter,v=>set('shooter',Number(v)));who.ariaLabel='Who holds it';
    opts.append(who,arms('held',HELD),say(now.bodies.length>1?'Touch somebody else: it takes the weapon, aims there and uses it.':'It needs a target. Add a body at the side.'));
  }
  else if(tool==='fire')opts.append(pick('What it does',Object.entries(PANICS),now.reacts,v=>{now.reacts=v;act({type:'rolls',on:v==='roll'})}),el('button',{id:'water',textContent:'Pour water',onclick:()=>act({type:'douse'})}),say('Touch a body to set that place alight.'));
  else opts.append(dialOf(PATHS,()=>{}),strength('speed',[.3,1.4,.1],'Speed',v=>num(v,1)+' m/s'),el('button',{id:'walk',textContent:'Walk',onclick(){const on=now.bodies.some((_,id)=>take.walking(frameNow(),id));act(...now.bodies.map((_,id)=>({type:'walk',id,angle:now.angle,power:on?0:now.speed})))}}),say('Everybody walks, or touch one of them to start and stop it.'));
  const down=now.bodies.flatMap((b,id)=>b.lies?[{type:'wake',id}]:[]);
  return el('div',{className:'armed'},el('div',{className:'row'},pick('What a touch does',Object.entries(TOOLS),tool,v=>{now.tool=v;actions();dirty=true}),
    el('div',{className:'row pushes'},...(down.length?[el('button',{id:'wake',textContent:'Get up',title:'Whoever lies down since the start gets up',onclick:()=>act(...down)}),...(now.thing?[el('button',{id:'hold',textContent:'Get up holding on',title:'The hands look for something to hold on to from the first try',onclick:()=>act(...down.map(e=>({...e,holds:true})))})]:[])]:[]),el('button',{id:'heal',textContent:'Heal',title:'All wounds are gone and the fire is out',onclick:()=>act({type:'douse'},{type:'heal'})}),el('button',{id:'push',textContent:'Start over',title:'Everybody stands as at the start (I)',onclick:again}))),opts);
}
function actions(){
  const row=$('acts'),from=()=>{now.calm=false;actions();again()};
  if(now.how==='free')row.replaceChildren(tools());
  else if(now.how==='rise')row.replaceChildren(el('div',{className:'row pushes'},el('button',{id:'push',className:'go',textContent:'From the start',title:'Everything from the start (I)',onclick:from}),
    ...(now.calm?[el('button',{id:'more',textContent:'Get up',title:'Right now (B)',onclick:push})]:[])));
  else if(now.how==='hold'){
    const touched=Array.isArray(now.place),fresh=()=>{actions();again()};
    const arms=pick('Weapon',HELD.map(k=>[k,WEAPONS[k][0]]),now.weapon,v=>{now.weapon=v;fresh()});arms.classList.add('arms');
    const place=select('spot',[...Object.entries(SPOTS).filter(([,[,on]])=>on.length===1).map(([k,[name]])=>[k,name]),...(touched?[['touch','Where you touched']]:[])],touched?'touch':now.place,v=>{if(v!=='touch'){now.place=v;fresh()}});
    place.ariaLabel='Where';
    const buttons=el('div',{className:'row pushes'},el('button',{id:'push',className:'go',textContent:'From the start',title:'Everything from the start (I)',onclick:from}),
      el('button',{id:'more',textContent:now.brings||now.weapon<7?'Shoot again':'Swing again',title:'Right now (B)',onclick:push}));
    row.replaceChildren(el('div',{className:'armed'},...(now.brings?[]:[arms]),el('div',{className:'row'},...(now.brings?[]:[place]),buttons)));
  }else if(now.how==='burn'){
    const [first,more]=KIND.burn,fresh=()=>{actions();again()};
    const place=pick('Where it catches fire',Object.entries(FIRES).map(([k,[name]])=>[k,name]),now.place,v=>{now.place=v;fresh()});
    const whom=now.bodies.length===1&&select('whom',GROWN(),now.bodies[0].who,v=>{Object.assign(now.bodies[0],{who:Number(v),name:WHO[v]});fresh()});
    if(whom)whom.ariaLabel='Who burns';
    // Who does what is what some scenarios compare.
    const own=now.bodies.some(b=>b.rolls!==undefined),does=!own&&pick('What it does',Object.entries(PANICS),now.reacts,v=>{now.reacts=v;fresh()});
    const buttons=el('div',{className:'row pushes'},el('button',{id:'push',className:'go',textContent:first,title:'Everything from the start (I)',onclick:from}),
      el('button',{id:'more',textContent:more,title:'Right now (B)',onclick:push}),el('button',{id:'water',textContent:'Pour water',title:'Puts it out right now, and wet cloth does not catch fire again',onclick:()=>act({type:'douse'})}));
    row.replaceChildren(el('div',{className:'armed'},el('div',{className:'row'},place,...(does?[does]:[])),el('div',{className:'row'},...(whom?[whom]:[]),buttons,el('div',{className:'hint',textContent:'Touch the body to set that place alight too.'}))));
  }else if(alive()){
    const [first,more]=KIND[now.how],crowd=now.src==='crowd',names=now.how==='walk'?PATHS:SIDES;
    const dial=dialOf(names,name=>{$('way').textContent=name;turned()});
    const s=slider(LIMIT[now.how],now.power,names[now.angle/45],strong);s.text();
    s.input.oninput=()=>{now.power=Number(s.input.value);s.text();turned()};
    // Who runs into whom has its way in the scenario.
    const buttons=el('div',{className:'row pushes'},el('button',{id:'push',className:'go',textContent:first,title:'Everything from the start, all at once (I)',onclick:from}));
    if(!crowd||now.how!=='walk'||now.calm)buttons.append(el('button',{id:'more',textContent:crowd&&now.how==='walk'?'Walk':more,title:'Right now, where they are (B)',onclick:push}));
    row.replaceChildren(...(crowd&&now.how==='walk'?[]:[dial]),s.box);
    if(crowd&&now.how==='walk')write(s.box.querySelector('#way'),'Speed');
    if(now.how==='blow')row.append(el('div',{className:'aims'},
      select('spot',[...Object.entries(SPOTS).map(([k,[name]])=>[k,name]),...(Array.isArray(now.place)?[['touch','Where you touched']]:[])],Array.isArray(now.place)?'touch':now.place,v=>{if(v!=='touch')now.place=v}),
      pick('Kind of blow',Object.entries(BLOWS).map(([k,[name]])=>[k,name]),now.blow,v=>{now.blow=v})));
    if(now.how==='weapon'){
      const bullet=WEAPONS[now.weapon][2],arms=pick('Weapon',WEAPONS.map(([name],k)=>[k,name]),now.weapon,v=>{now.weapon=v;actions();dirty=true});
      arms.classList.add('arms');
      if(now.each||bullet){s.input.hidden=true;s.box.querySelector('output').textContent='';s.box.append(el('span',{textContent:now.each?'All in the same place':bullet}))}
      // Weapons are for grown-ups only.
      const whom=now.bodies.length===1&&select('whom',GROWN(),now.bodies[0].who,v=>{Object.assign(now.bodies[0],{who:Number(v),name:WHO[v]});actions();again()});
      if(whom)whom.ariaLabel='Who is hit';
      const spots=[...Object.entries(VITALS),...Object.entries(SPOTS).filter(([,[,on]])=>on.length===1)].map(([k,[name]])=>[k,name]),touched=Array.isArray(now.place);
      const place=select('spot',[...spots,...(touched?[['touch','Where you touched']]:[])],touched?'touch':now.place,v=>{if(v!=='touch')now.place=v;if(VITALS[v]?.[2]!==undefined&&now.angle!==VITALS[v][2]){now.angle=VITALS[v][2];actions()}dirty=true});
      place.ariaLabel='Where';
      buttons.append(el('button',{id:'walk',textContent:'Walk',onclick(){const on=now.bodies.some((_,id)=>take.walking(frameNow(),id));act(...now.bodies.map((_,id)=>({type:'walk',id,angle:0,power:on?0:1.2})))}}),
        el('button',{id:'heal',textContent:'Heal',title:'All wounds are gone',onclick:()=>act({type:'heal'})}));
      const blood=select('bleeds',[[1,'Blood at real speed'],[3,'Blood 3 times as fast'],[5,'Blood 5 times as fast'],[10,'Blood 10 times as fast']],now.bleeds||1,v=>{now.bleeds=Number(v);act({type:'bleed',power:now.bleeds})});
      blood.title='How fast blood and breath run out';blood.ariaLabel='Speed of the blood';buttons.append(blood);
      row.replaceChildren(dial,el('div',{className:'armed'},...(now.each?[]:[arms]),el('div',{className:'row'},s.box,...(whom?[whom]:[]),place,buttons)));
    }else row.append(buttons);
    if(crowd&&now.how!=='blow'&&now.how!=='weapon')row.append(el('div',{className:'hint',textContent:`Touch somebody to push them there with ${TOUCH} N·s.`}));
  }else{
    now.power??=60;
    const s=slider([10,160,5],now.power,'Strength',()=>now.power+' N·s');s.text();
    s.input.oninput=()=>{now.power=Number(s.input.value);s.text()};
    row.replaceChildren(s.box,el('div',{className:'row pushes'},el('button',{id:'more',className:'go',textContent:'Push the chest',title:'Right now (B)',onclick:()=>act({type:'touch',part:2,dir:stage.away(),power:now.power})})),
      pick('State of mind',[[0,'Awake'],[1,'Unconscious'],[2,'Dead']],0,k=>act({type:'mind',k})),
      el('div',{className:'hint',textContent:'Touch the body anywhere else to push it there.'}));
  }
  // The same scenario without anything happening by itself.
  if(alive()&&now.how!=='free')row.querySelector('#push').after(el('button',{id:'calm',textContent:now.how==='rise'||now.how==='burn'||now.how==='hold'?'Start and wait':'Just stand',title:'Starts over and nothing happens until you do something (N)',ariaPressed:String(!!now.calm),onclick(){now.calm=true;actions();again()}}));
  row.querySelectorAll('button').forEach(b=>b.addEventListener('click',()=>b.blur()));
}

// ---- the panel at the side: what stands behind it, or what to change
function toggle(which){side=side===which?null:which;panel();dirty=true}
let rows=[];
function panel(){
  $('details').setAttribute('aria-expanded',side==='about');$('change').setAttribute('aria-expanded',side==='build');
  const box=$('side');rows=[];
  if(side==='build'&&!alive())side=null;
  box.hidden=!side;
  if(side)box.replaceChildren(...(side==='build'?build():about()));
}
const field=(name,control)=>el('label',{className:'field'},name,control);
// The stage of `Build your own`: who is there, where, on what and next to what.
function place(){
  const n=now.bodies.length,face=now.placed==='face'&&!now.thing&&n>1,row=face?n-1:n;
  now.bodies.forEach((b,i)=>{const k=face?i-1:i;b.at=face&&!i?[0,0]:[face?-2.6:0,(k-(row-1)/2)*(now.thing===5?1.3:1.1)];b.turned=face&&i?180:0});
}
function compose(){
  const changed=()=>{now.shooter=Math.min(now.shooter,now.bodies.length-1);place();actions();panel();again()},lies=i=>{const c=el('input',{type:'checkbox',id:'lies'+i,checked:!!now.bodies[i].lies,onchange(){now.bodies[i].lies=c.checked;changed()}});return c};
  const body=(b,i)=>{
    const top=el('div',{className:'row'},el('b',{textContent:`${i+1}.`}));
    if(now.bodies.length>1)top.append(el('button',{className:'plain',textContent:'Remove',onclick(){now.bodies.splice(i,1);changed()}}));
    const box=el('section',{className:'body'},top,field('Who',select('who'+i,GROWN(),b.who,v=>{b.who=Number(v);b.name=WHO[v];changed()})),
      field('Way up',select('way'+i,waysUp(),b.way,v=>{b.way=Number(v);changed()})),field('Lies down',lies(i)));
    box.style.setProperty('--who',INKS[i]);return box;
  };
  return [el('h3',{textContent:'The stage'}),el('section',{},field('Ground',select('floor',GROUNDS.map(([name],k)=>[k,name]),now.ground,v=>{now.ground=Number(v);changed()})),
    field('Hold on to',select('thing',THINGS.map((name,k)=>[k,name]),now.thing,v=>{now.thing=Number(v);changed()})),
    ...(now.bodies.length>1&&!now.thing?[field('Placed',select('placed',[['row','Side by side'],['face','Facing the first']],now.placed,v=>{now.placed=v;changed()}))]:[])),
    ...now.bodies.map(body),...(now.bodies.length<5?[el('button',{id:'addBody',textContent:'Add a body',onclick(){const b=now.bodies.at(-1);now.bodies.push({...b});changed()}})]:[]),
    el('p',{className:'small',textContent:'A change here starts the stage over. Lies down: it starts on the floor and waits for Get up. With something to hold on to, they reach for it when they stumble or when getting up fails.'})];
}
const GROWN=()=>Object.entries(WHO).filter(([k])=>Number(k)<7),waysUp=()=>Object.entries(WAYS).filter(([k])=>trained||Number(k)!==NET);
function build(){
  if(now.how==='free')return compose();
  const crowd=now.src==='crowd',walks=now.how==='walk',changed=()=>{actions();again()};
  const ways=waysUp();
  const body=(b,i)=>{
    const child=b.who>6,top=el('div',{className:'row'},el('b',{textContent:crowd?b.name:`Body ${i+1}`}));
    if(!crowd&&now.bodies.length>1)top.append(el('button',{className:'plain',textContent:'Remove',onclick(){now.bodies.splice(i,1);changed()}}));
    const catches=el('input',{type:'checkbox',id:'catch'+i,checked:b.catches,onchange(){b.catches=catches.checked;changed()}});
    const box=el('section',{className:'body'},top,field('Who',select('who'+i,// Children only where nobody is pushed.
      now.young?Object.entries(WHO):GROWN(),b.who,v=>{b.who=Number(v);if(crowd)b.name=WHO[v];if(b.who>6)b.ground=0;changed()})),
      field('Way up',select('way'+i,ways,b.way,v=>{b.way=Number(v);changed()})));
    // A child's prints would not fit the ground of the others.
    if(!crowd&&!walks&&!now.young&&!child)box.append(field('Ground',select('ground'+i,GROUNDS.map(([name],k)=>[k,name]),b.ground,v=>{b.ground=Number(v);changed()})));
    if(crowd||!walks&&!now.young)box.append(field('Catches itself',catches));
    box.style.setProperty('--who',INKS[i]);return box;
  };
  const out=[el('h3',{textContent:'Change it'}),...now.bodies.map(body)];
  if(!crowd&&now.bodies.length<3)out.push(el('button',{id:'addBody',textContent:'Add a body',onclick(){now.bodies.push({...now.bodies.at(-1)});changed()}}));
  if(!crowd)out.push(el('section',{},field('What happens',select('how',now.young?[['rise','They get up'],['walk','They walk']]:[['push','They are pushed'],['brake','The train brakes'],['walk','They walk'],['rise','They lie and get up']],now.how,v=>{now.how=v;now.power={push:60,brake:2,walk:now.young?.8:1.2}[v];now.angle=0;now.seconds=Math.max(now.seconds,v==='walk'?20:14);changed()})),
    ...(walks||now.young||now.how==='rise'?[]:[field('Hold',select('bar',BARS.map((name,k)=>[k,name]),now.bar,v=>{now.bar=Number(v);changed()}))]),
    ...(now.young?[]:[field('Backpack',select('bag',[[0,'None'],[10,'10 kg'],[20,'20 kg'],[40,'40 kg']],now.bag,v=>{now.bag=Number(v);act({type:'bag',power:now.bag})}))])));
  if(now.bodies.some(b=>b.who===2))out.push(el('button',{textContent:'Let the drunk one sway differently',onclick(){now.seed=(now.seed||1)+1;again()}}));
  if(scene!==FREE)out.push(el('button',{textContent:'Back to the original scenario',onclick(){now=clone(scene);changed()}}));
  out.push(el('p',{className:'small',textContent:(crowd?'Every change starts the scenario over.':'The backpack goes on at once, everything else starts the scenario over.')+' Catches itself: after a push it fights harder for its balance with arms, trunk and steps.'}));
  return out;
}
function about(){
  const out=[el('h3',{textContent:'Details'})];
  if(now.src==='bench'&&take)out.push(joints());
  if(scene.fact.length)out.push(el('section',{},...scene.fact.map(textContent=>el('p',{textContent}))));
  const traits=take?.tracks.filter(t=>t.traits).filter((t,i,all)=>all.findIndex(o=>o.body.who===t.body.who)===i);
  if(traits?.length)out.push(el('section',{id:'traits'},...traits.map(t=>{
    const [power,reaction,tiring,grit,drunk,kilos,fat,muscle]=t.traits,plain=t.body.who<4;
    const line=el('div',{},el('b',{textContent:WHO[t.body.who]}),` ${num(kilos)} kg · `+(plain?`strength ${num(power*100)}% · reaction ${num(reaction*1000)} ms · tiring ${num(tiring*100)}% · `+[grit<1?'gives up':'never gives up',drunk?'sways':''].filter(Boolean).join(' · '):t.scale<1?`${num(t.scale*1.75,2)} m tall`:`fat ${num(fat*100)}% · muscle ${num(muscle*100)}%`));
    line.style.setProperty('--who',t.ink);return line;
  })));
  const bench=now.src==='bench';
  out.push(el('section',{},select('metric',METRICS.filter(([k])=>bench||k!=='past'&&k!=='joint'),bench||!['past','joint'].includes(metric)?metric:metric='com',v=>{metric=v;dirty=true}),el('canvas',{id:'graph'})));
  const seen=now.src==='crowd'?['stand','step','guard','losing','down','rest','rise','grip','walk','out',...(['weapon','hold','free'].includes(now.how)?['dead']:[])]:now.src==='live'?['stand','step','guard','losing','down','rest','rise','grip','swim','walk']:['stand','step','fell','out','dead'];
  out.push(el('section',{},el('p',{className:'small',textContent:'Colours of the timeline'}),el('div',{id:'legend'},...seen.map(k=>{const e=el('span',{textContent:STATE[k][0]});e.style.setProperty('--c',STATE[k][1]);return e}))));
  const trail=el('input',{type:'checkbox',id:'trail',checked:show.trail,onchange(){show.trail=trail.checked;dirty=true}});
  const looks=el('section',{});
  looks.append(field('Look',select('model',Object.entries(MODELS),show.model,v=>{show.model=v;keep('yatmaz-model',v);dirty=true})));
  looks.append(field('Path of the center',trail));
  out.push(looks,el('p',{className:'small',textContent:'Live physics, not a recording. Go back and push differently, and it is worked out anew from there. Keys: Space play, ← → frame, R restart, T slow motion, B push again, N start and wait.'}));
  return out;
}
// Each joint with its usual range and where it is now.
function joints(){
  const {table}=take,box=el('section',{});
  rows=PART.slice(1).map((name,i)=>{
    const j=i+1,{range:[[lo,hi]],neutral}=table[j],from=lo-22,to=hi+22,x=v=>Math.max(0,Math.min(1,(v-from)/(to-from)))*100;
    const bar=(cls,left,width)=>{const e=el('i',{className:cls});e.style.left=left+'%';if(width!==undefined)e.style.width=width+'%';return e},mark=bar('now',0),out=el('output');
    const b=el('button',{className:'joint',onclick(){joint=j;metric='joint';$('metric').value='joint';b.blur();dirty=true}},el('span',{textContent:name}),
      el('span',{className:'strip'},bar('span',x(lo),x(hi)-x(lo)),bar('rest',x(neutral[0])),mark),out);
    return {b,j,x,mark,out};
  });
  box.append(el('div',{},...rows.map(r=>r.b)),el('p',{id:'jointNote',className:'small'}),
    el('div',{id:'legend'},...[['#465264','Usual range'],['#a6e26a','Now'],['#9fb0c5','At rest']].map(([c,t])=>{const e=el('span',{textContent:t});e.style.setProperty('--c',c);return e})),
    pick('Ground',[[0,'Flat floor'],[1,'Stairs']],now.scene||0,k=>{now.scene=k;now.event=null;again()}),
    ...['Gravity','Soft limits','Resting pose'].map((name,k)=>{const c=el('input',{type:'checkbox',id:'switch'+k,checked:true,onchange(){act({type:'switch',k,on:c.checked})}});return field(name,c)}),
    el('button',{id:'forearm',textContent:'Lift and drop the forearm',title:'Lifts the left forearm, then lets the muscle go (K)',onclick:forearm}));
  return box;
}
function forearm(){if(now.src!=='bench'||!take)return;joint=5;metric='joint';if($('metric'))$('metric').value='joint';act({type:'forearm'})}
function jointRows(i){
  const {angles}=take.tracks[0].extra[i],{on}=take.at(i);
  for(const {b,j,x,mark,out} of rows){
    let past=-Infinity;const {axes,range}=take.table[j];
    for(let k=0;k<axes;k++)past=Math.max(past,range[k][0]-angles[j*3+k],angles[j*3+k]-range[k][1]);
    mark.style.left=x(angles[j*3])+'%';b.classList.toggle('past',past>1);b.classList.toggle('near',past<=1&&past>-6);b.setAttribute('aria-pressed',joint===j);
    write(out,past>1?`+${num(past)}°`:num(angles[j*3])+'°');
  }
  on.forEach((v,k)=>{$('switch'+k).checked=v});
  const t=take.table[joint];
  write($('jointNote'),`${PART[joint]}: `+Array.from({length:t.axes},(_,k)=>`${['bend','twist','sideways'][k]} ${num(angles[joint*3+k])}° (${num(t.range[k][0])} to ${num(t.range[k][1])}, at rest ${num(t.neutral[k])}°)`).join(' · ')+'. A red number is how far it is past its usual range.');
}

// ---- drawing
// Under the name: how long it has been down, or how it walks.
function second(t,i){
  const x=t.extra?.[i];
  if(x?.choice===9){const a=t.centers[Math.max(0,i-60)],b=t.centers[i],n=Math.min(60,i);return n>30?num(Math.hypot(b[0]-a[0],b[2]-a[2])*t.scale*60/n,1)+' m/s':''}
  if(x?.choice===8)return '';
  if(x?.past>1)return `farthest past: ${PART[t.extra[i].angles?worst(t.extra[i].angles):0].toLowerCase()}, ${num(x.past)}°`;
  let k=i;
  if(t.down[i]){while(k>0&&t.down[k-1])k--;return `down for ${num((i-k)/RATE,1)} s`}
  while(k>0&&!t.down[k])k--;
  if(!t.down[k])return '';
  const up=k+1;while(k>0&&t.down[k-1])k--;
  return `got up in ${num((up-k)/RATE,1)} s`;
}
const worst=angles=>{let best=1,far=-Infinity;for(let j=1;j<16;j++)for(let k=0;k<take.table[j].axes;k++){const [lo,hi]=take.table[j].range[k],d=Math.max(lo-angles[j*3+k],angles[j*3+k]-hi);if(d>far){far=d;best=j}}return best};
const REASON=['','the balance is lost','the legs are spent','','','the wound does not let it get up'];
const to=place=>(/^both/i.test(place)?'to ':'to the ')+place.toLowerCase();
// What happened last to somebody in a crowd.
function deed(i){
  if(now.how==='free'){
    const e=take.events.findLast(e=>e.t<=i&&!['rolls','aim','wake'].includes(e.type)),one=e?.id>=0&&take.tracks.length>1?take.tracks[e.id].name+' · ':'',h=take.hits.findLast(h=>h.t<=i);
    if(!e)return 'Waiting for you';
    if(e.type==='shoot'||e.type==='arm')return h&&h.t>=e.t?`${WEAPONS[h.weapon][0]} ${h.id<0?'missed':`to the ${STRUCK[h.met]}, harm ${num(h.harm*100)}%`}`:one+'Aiming';
    if(e.type==='weapon')return `${one}${WEAPONS[e.weapon][0]} to the ${STRUCK[e.met??e.part]}`+(e.harm?`, harm ${num(e.harm*100)}%`:'');
    if(e.type==='blow')return `${one}To the ${STRUCK[e.met??e.part]}, ${num(e.given)} N·s`;
    return one+({walk:e.power?`Walking, ${num(e.power,1)} m/s`:'Standing',ignite:'Set alight',douse:'Water poured',heal:'Healed'}[e.type]||'');
  }
  if(!take.events.some(e=>e.type!=='aim'))return now.how==='hold'?'Aiming':'Waiting for you';
  if(now.how==='rise')return 'Getting up';
  const e=take.events.findLast(e=>e.t<=i&&e.type!=='faint'&&e.type!=='heal'&&e.type!=='bleed'&&e.type!=='wake')||take.events.find(e=>e.main)||take.events[0],who=take.tracks.length>1&&e.id>=0?take.tracks[e.id].name+' · ':'',from=SIDES[e.angle/45];
  if(now.how==='burn')return e.type==='douse'?'Water poured':e.t>i?'About to catch fire':(take.tracks.length>1?'':'Alight: '+(FIRES[now.place]?.[0]||'where you touched').toLowerCase()+' · ')+(now.bodies.some(b=>b.rolls!==undefined)?'One runs, one rolls':PANICS[now.reacts]);
  if(e.type==='walk')return who+(e.power?`Walking, ${num(e.power,1)} m/s`:'Standing');
  if(now.how==='hold'){
    const h=take.hits.findLast(h=>h.t<=i),by=h&&take.tracks[h.by].name,name=h&&WEAPONS[h.weapon][0];
    if(!h)return 'Aiming';
    return (by===name?'':by+' · ')+name+' '+(h.id<0?h.weapon>6?'missed':'missed':`to the ${STRUCK[h.met]}, harm ${num(h.harm*100)}%`);
  }
  if(e.type==='weapon')return who+[WEAPONS[e.weapon][0],from.toLowerCase(),to(e.place&&(e.met??e.part)===e.part?VITALS[e.place]?.[0].split(',')[0]||SPOTS[e.place][0]:STRUCK[e.met??e.part])].join(' ')+(e.harm&&e.t<=i?`, harm ${num(e.harm*100)}%`:'');
  // An arm can be in the way, and a light part takes only so much.
  const place=e.type==='blow'&&to(e.place&&(e.met??e.part)===e.part?SPOTS[e.place][0]:STRUCK[e.met??e.part]);
  return who+[from,place,`${num(e.given||e.power)} N·s`,e.given<e.power-.5&&'(it takes no more)'].filter(Boolean).join(' ');
}
function caption(i){
  const t=num((i-take.before)/RATE,1)+' s'+(rate===1?'':` · ${num(rate,rate===.25?2:1)}×`);
  if(now.src==='crowd')return deed(i)+' · '+t;
  if(now.src==='live'){
    if(!take.events.length)return 'Waiting for you · '+t;
    if(now.how==='rise')return 'Getting up · '+t;
    const e=take.last(i)||take.events[0],w=take.events.findLast(e=>e.t<=i&&e.type!=='bag')||take.events.find(e=>e.type!=='bag')||e;
    const from=(w.type==='walk'?PATHS:SIDES)[w.angle/45],k=w.type;
    // Only the backpack was changed.
    if(k==='bag')return 'Standing · '+t;
    return (k==='walk'&&!w.power?'Standing':`${from} ${num(w.power,k==='push'?0:k==='brake'?2:1)}${UNIT[k]||''}`)+' · '+t;
  }
  return t;
}
function draw(){
  dirty=false;
  if(!take)return;
  const i=Math.min(frameNow(),take.length-1);
  // Turned while a panel is narrow, the bodies stand below each other.
  stage.draw(pos,{...show,ready:now.how==='weapon'&&!(now.each&&take.events.some(e=>e.type==='weapon'&&e.t<=pos))?strikes(now):[]});
  const boxes=stage.boxes(),who=$('labels').children,n=take.tracks.length;
  take.tracks.forEach((t,k)=>{
    const [x,y,w,h]=take.together?[boxes[0][2]*k/n,0,boxes[0][2]/n,boxes[0][3]]:boxes[k],box=who[k],at=Math.min(i,t.poses.length-1),e=t.extra?.[at];
    box.style.cssText=`--who:${t.ink};left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
    const why=side==='about'&&e&&e.choice>1&&e.choice<5&&REASON[e.reason];
    write(box.children[1],(e?.fire?.[128]>.06&&e.choice===9?'Running in panic':t.states[at][0])+(why?` · gave up: ${why}`:e?.steps&&(e.choice<2||e.choice===9)?` · ${e.steps} step${e.steps===1?'':'s'}`:''));
    write(box.children[2],second(t,at));
    const burnt=e?.fire?.[132]>0;
    if(e?.health){hurt(box,e.health,burnt&&e.fire,burnt?scorched(e):'')}
    if(k&&!take.together)who[n+k-1].style.cssText=x?`left:${x}px;top:0;bottom:0;width:1px`:`top:${y}px;left:0;right:0;height:1px`;
  });
  write($('caption'),caption(i));
  write($('play'),playing?'❚❚':'▶');
  for(const b of $('speed').children)b.setAttribute('aria-pressed',Number(b.value)===rate);
  if(now.src==='live'&&now.how!=='rise'&&$('more'))write($('more'),now.how==='walk'?take.walking(i)?'Stop':'Walk':KIND[now.how][1]);
  if($('walk'))write($('walk'),take.walking(i)?'Stop':'Walk');
  timeline(i);
  if(side==='about'){graph(i);if(rows.length)jointRows(i)}
}
function canvas(id){
  const c=$(id),w=c.clientWidth,h=c.clientHeight,r=Math.min(devicePixelRatio,2);
  if(c.width!==Math.round(w*r)||c.height!==Math.round(h*r)){c.width=Math.round(w*r);c.height=Math.round(h*r)}
  const g=c.getContext('2d');g.setTransform(r,0,0,r,0,0);g.clearRect(0,0,w,h);g.font='12px Inter, system-ui, sans-serif';
  return [g,w,h];
}
// What each of them does over time. It is also the slider of the player.
const TOP=2,ROW=20;
function timeline(i){
  const [g,w]=canvas('track'),end=Math.max(1,take.end-1),x=f=>w*f/end;
  take.tracks.forEach((t,k)=>{
    const y=TOP+k*ROW,s=t.states;
    g.fillStyle='#1b2129';g.fillRect(0,y,w,ROW-3);
    for(let a=0;a<s.length;){let b=a;while(b<s.length&&s[b]===s[a])b++;g.fillStyle=s[a][1];g.fillRect(x(a),y,Math.max(1,x(b)-x(a)),ROW-3);a=b}
    g.fillStyle=t.ink;g.fillRect(0,y,3,ROW-3);
  });
  const low=TOP+take.tracks.length*ROW;
  g.fillStyle='#ffcc60';for(const e of take.events)g.fillRect(x(e.t)-1,0,2,low-1);
  g.fillStyle='#a6b3c0';g.textAlign='center';
  const seconds=end/RATE,step=[1,2,5,10,20].find(s=>w/seconds*s>44)||30;
  for(let s=0;s*RATE+take.before<=end;s+=step){const p=x(s*RATE+take.before);if(p>8&&p<w-12)g.fillText(s+' s',p,low+13)}
  g.fillStyle='#fff';g.fillRect(x(i)-1.5,0,3,low-1);g.beginPath();g.arc(x(i),low+1,5,0,7);g.fill();
  const c=$('track');c.setAttribute('aria-valuemax',take.end-1);c.setAttribute('aria-valuenow',i);c.setAttribute('aria-valuetext',num((i-take.before)/RATE,1)+' seconds');
}
let lines={};
function graph(i){
  const [g,w,h]=canvas('graph');if(!w)return;
  // Worked out again only when there is something new, at most four times a second while it runs.
  const key=[opened,metric,joint].join(),n=take.length;
  if(lines.key!==key||lines.n!==n&&(!playing||n<lines.n||n-lines.n>14))lines={key,n,all:take.tracks.map(t=>series(take,t,metric,joint))};
  const {all}=lines,deg=metric==='past'||metric==='joint',flat=all.flat();if(!flat.length)return;
  let lo=Infinity,hi=-Infinity;for(const v of flat){if(v<lo)lo=v;if(v>hi)hi=v}
  const step=[.05,.1,.25,.5,1,2,5,10,30,60,90].find(s=>(hi-lo)/s<=3.2)||180;
  lo=Math.floor(lo/step)*step;hi=Math.max(lo+step,Math.ceil(hi/step)*step);
  const L=40,x=f=>L+(w-L-6)*f/Math.max(1,take.end-1),y=v=>8+(h-30)*(hi-v)/(hi-lo);
  for(let v=lo;v<=hi+1e-6;v+=step){g.fillStyle='#343e49';g.fillRect(L,y(v),w-L-6,1);g.fillStyle='#a6b3c0';g.textAlign='left';g.fillText(num(v,deg?0:step<.5?2:1)+(deg?'°':''),0,y(v)+4)}
  all.forEach((line,k)=>{g.strokeStyle=take.tracks[k].ink;g.lineWidth=1.8;g.beginPath();line.forEach((v,f)=>g.lineTo(x(f),y(v)));g.stroke()});
  g.fillStyle='#fffa';g.fillRect(x(i),2,1,h-22);
  let left=L;
  all.forEach((line,k)=>{const v=line[Math.min(i,line.length-1)];if(v===undefined)return;const text=num(v,deg?0:2)+(deg?'°':' m');g.fillStyle=take.tracks[k].ink;g.textAlign='left';g.font='600 13px Inter, system-ui, sans-serif';g.fillText(text,left,h-3);left+=g.measureText(text).width+16});
}

// ---- the player
const play=on=>{if(on&&take&&frameNow()>=take.end-1)pos=0;playing=on;wanted=null;$('after').hidden=true;dirty=true};
function seek(f){
  if(!take)return;
  playing=false;$('after').hidden=true;f=Math.max(0,Math.min(take.end-1,f));
  // Ahead of what the physics has worked out: it hurries there.
  wanted=f>take.length-1?f:null;pos=Math.min(f,take.length-1);dirty=true;
}
const restart=()=>{pos=0;play(true)};
const pace=v=>{rate=v;dirty=true};
$('speed').append(...MOMENT.map(v=>el('button',{value:v,textContent:num(v,v===.25?2:v===1?0:1)+'×',title:v===.25?'Slow motion (T)':'',onclick(){pace(v);this.blur()}})));
$('play').onclick=()=>play(!playing);$('restart').onclick=restart;
$('prev').onclick=()=>seek(frameNow()-1);$('next').onclick=()=>seek(frameNow()+1);
$('replay').onclick=()=>{pace(1);restart()};$('slowly').onclick=()=>{pace(.25);restart()};
$('following').onclick=()=>{location.hash=following().id};
$('view').onchange=e=>{look(e.target.value);e.target.blur()};
$('change').onclick=()=>toggle('build');$('details').onclick=()=>toggle('about');
$('menu').onclick=()=>listing(true);$('close').onclick=()=>{listing(false);$('menu').focus()};
$('list').addEventListener('click',e=>{if(e.target.closest('a'))listing(false)});
for(const id of ['play','restart','prev','next','replay','slowly','following','change','details'])$(id).addEventListener('click',()=>$(id).blur());
const track=$('track');
const scrub=e=>{const b=track.getBoundingClientRect();seek(Math.round((e.clientX-b.left)/b.width*(take.end-1)))};
track.onpointerdown=e=>{if(!take)return;track.setPointerCapture(e.pointerId);scrub(e)};
track.onpointermove=e=>{if(track.hasPointerCapture(e.pointerId))scrub(e)};
const following=()=>{const all=ALL.filter(s=>s!==FREE);return all[(all.findIndex(s=>s.id===scene.id)+1)%all.length]};
function finish(){
  playing=false;
  // The bench has no end to speak of, it just waits.
  if(now.src==='bench'&&!scene.event||document.body.classList.contains('bare'))return;
  $('following').textContent='Next: '+following().name;$('slowly').hidden=rate<1;$('after').hidden=false;
}
addEventListener('keydown',e=>{
  if(e.key==='Escape'&&document.body.classList.contains('listing')){listing(false);return}
  if(typing(e)||!take)return;
  const more=()=>$('more')?.click();
  const f={' ':()=>play(!playing),r:restart,t:()=>pace(rate===1?.25:1),b:more,i:()=>$('push')?.click(),n:()=>$('calm')?.click(),k:forearm,arrowleft:()=>seek(frameNow()-1),arrowright:()=>seek(frameNow()+1)}[e.key.startsWith('Arrow')?e.key.toLowerCase():e.key.toLowerCase()];
  if(f){e.preventDefault();f()}
});
new ResizeObserver(()=>{dirty=true}).observe($('scene'));
new ResizeObserver(()=>{dirty=true}).observe($('track'));
const go=()=>{const s=ALL.find(s=>s.id===location.hash.slice(1))||ALL[0];if(s!==scene)start(s)};
addEventListener('hashchange',go);

let trained=false,last=performance.now();
function tick(time){
  const dt=Math.min(.05,Math.max(0,time-last)/1000);last=time;
  if(take){
    if(wanted!==null){
      const until=performance.now()+14;
      while(take.length<=wanted&&performance.now()<until)take.more();
      pos=Math.min(wanted,take.length-1);if(pos===wanted)wanted=null;dirty=true;
    }else if(playing){
      const next=Math.min(take.end-1,pos+dt*RATE*rate),need=Math.ceil(next);
      const until=performance.now()+40;
      while(take.live&&take.length<=need&&performance.now()<until)take.more();
      pos=Math.min(next,take.length-1);dirty=true;
      if(pos>=take.end-1)finish();
    }
    if(dirty)draw();
  }
  requestAnimationFrame(tick);
}
list();
try{
  trained=await open({load,network});
  // Without the weights the standard is the way written by hand.
  if(!trained)for(const s of ALL)s.bodies?.forEach(b=>{if(b.way===NET)b.way=LIKE});
  go();requestAnimationFrame(tick);
}catch(e){$('loading').textContent='The physics did not open. Reload the page; it needs a browser with WebGL 2.';console.error(e)}
// Deterministic access for the page test and the pictures.
window.lab={ALL,stage,ready:()=>!!take,start:async id=>{location.hash=id;const s=ALL.find(s=>s.id===id);if(s!==scene||!take)await start(s);playing=false},
  at(second){const f=Math.round(second*RATE)+take.before;playing=false;while(take.live&&take.length<=f)take.more();pos=Math.min(f,take.length-1);draw()},
  get take(){return take},get pos(){return pos},get playing(){return playing},get now(){return now},act,seek};

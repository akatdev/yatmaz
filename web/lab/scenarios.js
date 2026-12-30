// Every scenario of the laboratory, in one list. A scenario is a set of options for the one
// player: `src` says where its bodies come from (source.js), `look` what to watch, `fact`
// the numbers behind it, which only the details show.

// As `CAST` and `CHILDREN` in wasm/src/cast.rs count them.
export const WHO={0:'Normal',1:'Old',2:'Drunk',4:'110 kg muscular',5:'110 kg fat',6:'180 kg fat',7:'2 years',8:'3 years',9:'5 years',10:'8 years'};
// How a body gets up, as `cast_role` counts it.
export const HAND=1,NET=2,LIKE=3;
export const WAYS={[NET]:'Neural network (standard)',[LIKE]:'Hand-written',[HAND]:'Hand-written, no balanced stance'};
export const BARS=['None','Side rail','Front rail','Pole'];
export const SIDES=['From the front','From the front right','From the right','From the back right','From behind','From the back left','From the left','From the front left'];
export const PATHS=['Forward','Forward right','Right','Back right','Back','Back left','Left','Forward left'];

// Balance as the page shows it came after most of the counting.
const MEASURED='Counted with catching after a push switched off. Here it is on.';

const all=who=>who.map(who=>({who}));
// Bodies of the live physics: who, way up, ground (grounds.js) and whether it fights for its balance.
const live=(bodies,rest)=>({src:'live',how:'push',angle:0,power:50,bar:0,bag:0,seconds:14,
  bodies:bodies.map(b=>({way:NET,ground:0,catches:true,...b})),...rest});

// Where a blow can land: part and place on it in m. Another place is a tap on the body.
export const SPOTS={head:['Head',[[3,[0,0,0]]]],chest:['Chest',[[2,[0,.05,0]]],[2,[-.07,.05,0]]],belly:['Belly',[[1,[0,0,0]]],[1,[.06,-.02,0]]],hips:['Hips',[[0,[0,0,0]]]],
  lshoulder:['Left shoulder',[[4,[0,.1,0]]]],rshoulder:['Right shoulder',[[7,[0,.1,0]]]],lknee:['Left knee',[[11,[0,.2,0]]]],rknee:['Right knee',[[14,[0,.2,0]]]],
  knees:['Both knees',[[11,[0,.2,0]],[14,[0,.2,0]]]],larm:['Left upper arm',[[4,[0,0,0]]]],rarm:['Right upper arm',[[7,[0,0,0]]]],
  lthigh:['Left thigh',[[10,[0,0,0]]]],rthigh:['Right thigh',[[13,[0,0,0]]]],lshin:['Left shin',[[11,[0,0,0]]]],rshin:['Right shin',[[14,[0,0,0]]]]};
// Where a weapon kills: the place, and the side from which it gets there if not from ahead.
export const VITALS={heart:['Heart',[2,[.042,-.03,0]]],carotid:['Carotid artery',[3,[.032,-.13,0]]],throat:['Throat',[3,[0,-.13,0]]],brain:['Brain',[3,[0,.02,0]]],
  spine:['Spine, from behind',[2,[0,-.02,0]],180],groin:['Femoral artery',[10,[-.03,.12,0]]]};
// And how long it takes to give all of its strength, in s.
export const BLOWS={club:['Club',.01],punch:['Punch',.03],kick:['Kick',.1],shove:['Shove',.2]};
// What there is to strike with, as `WEAPONS` in wasm/src/crowd.rs counts it: name, how it is
// drawn (weapons.js) and, for a gun, what its bullet carries.
export const WEAPONS=[['.22','revolver','0.8 N·s, 140 J'],['9 mm','pistol','2.8 N·s, 490 J'],['.45','pistol','3.9 N·s, 505 J'],['.44 Magnum','revolver','6.9 N·s, 1510 J'],['5.56','rifle','3.7 N·s, 1750 J'],
  ['.308','sniper','7.9 N·s, 3270 J'],['Shotgun','shotgun','12 N·s, 2400 J'],['Knife','knife'],['Sword','sword'],['Spear','spear'],['Club','club']];
// Bodies that share one world. The first looks to the left and is the one who is pushed or
// struck. `plan`: second, what and to whom; `main` is what the controls below change.
const crowd=(bodies,plan,rest)=>({src:'crowd',how:'push',angle:180,power:160,seconds:14,view:'side',...rest,plan,
  bodies:bodies.map(([name,x,z,turned=0,who=0])=>({name,at:[x,z],turned,who,way:NET,catches:true}))});

// Weapons: `weapon` counts in WEAPONS, `each` gives everybody a weapon of its own.
const armed=(bodies,plan,rest)=>crowd(bodies,plan,{how:'weapon',weapon:1,place:'chest',angle:0,power:1,view:'side',...rest});
const HIT={type:'weapon',main:true};
const BULLETS='Push and energy of the bullets come from measurements by Karger and Kneubuehl (1996), 5.56 is our own estimate. The push of knife, sword, spear and club comes from measurements with people, the harm they do is a guess.';
const BLOOD='The amount of blood follows the weight, 5 litres in this body. Blood pressure holds until a third of it is gone and then drops (from emergency medicine sources). How fast the vessels bleed, and that a hand halves it, are guesses.';
// Fire: where it starts, 16 is all over, and what somebody does about it.
export const FIRES={leg:['Left trouser leg',11],arm:['Right sleeve',8],chest:['Chest',2],all:['All over',16]};
export const PANICS={run:'Panics and runs',roll:'Lies down and rolls'};
const burns=(bodies,{rolls,...rest}={})=>{const s=crowd(bodies.map(([name,z,who=0])=>[name,0,z,0,who]),[{s:.7,type:'ignite',main:true},...(rest.water?[{s:rest.water,type:'douse'}]:[])],{how:'burn',place:'leg',reacts:'run',seconds:30,view:'three',...rest});rolls?.forEach((on,i)=>{s.bodies[i].rolls=on});return s};
// Somebody who holds the weapon and uses it himself: `weapon` is what the first one holds, `place`
// where on the second it goes. With `brings` everybody has his own.
const holds=(bodies,plan,rest)=>crowd(bodies,plan,{how:'hold',weapon:1,place:'chest',power:1,seconds:12,view:'side',...rest});
export const HELD=[0,1,2,3,4,5,6,8,10];
export const reach=weapon=>weapon>6?1.1:3;
const FACING=[['Armed',0,0,180],['Target',3,0]],SHOOT=[{s:-.2,type:'aim',id:0,who:1},{s:1,type:'shoot',id:0,main:true}];
const RECOIL='The recoil equals the forward push of bullet and powder gas, by the SAAMI formula: .22 0.9, 9 mm 3.5, .44 8.5, 5.56 6.4, .308 12.1, shotgun 13.3 N·s. 9 mm and .44 agree with known values, for the others we assumed the weight of the powder.';

// What kills, and how long that takes.
const VITAL=['Vital places',[
  {id:'heart',name:'Bullet to the heart',...armed([['Normal',0,0]],[{s:.7,...HIT}],{place:'heart',seconds:16}),thumb:6,
   look:'Shot in the heart, it does not fall at once: it stands for some seconds, loses its strength, collapses and faints.',
   fact:['In all 16 trials it fell after 5 seconds on average and fainted after 10. Once the heart stops, consciousness was measured to end within 4-10 seconds (Rossen; Smith).','With a small hole the heart keeps working: hit by a .22 it still stood after a minute, but 23% of its blood was gone. Real cases also include people who stayed on their feet for minutes with a small hole (Karger 1999).',BLOOD]},
  {id:'heart-walking',name:'Bullet to the heart while walking',...armed([['Normal',0,0]],[{s:-.3,type:'walk',id:0,angle:0,power:1.2},{s:3.2,...HIT},{s:14,type:'walk',id:0,angle:0,power:0}],{place:'heart',seconds:16}),thumb:8,
   look:'After the shot it takes a few more steps, then its knees give way.',
   fact:['In all 16 trials it fell after 5 seconds on average, having walked about 2 metres since the shot.']},
  {id:'carotid',name:'Knife to the carotid artery',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:7,place:'carotid',bleeds:5,seconds:32}),thumb:4,
   look:'It holds its neck with both hands. As the blood goes it gets dizzy, staggers, falls and faints.',
   fact:['Blood runs 5 times as fast here: in 16 trials it fell after 19 seconds on average and fainted after 26. At real speed 76 and 98 seconds. Change the speed with the choice above.','Once the hands reach the neck the bleeding goes from 48 to 24 millilitres a second. Clutching the wound is asked of the muscles, whether the hand gets there is up to the body.',BLOOD]},
  {id:'throat',name:'Knife to the throat',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:7,place:'throat',bleeds:3,seconds:40}),thumb:4,
   look:'It gets no air: it clutches its throat, bends forward and tries to breathe. It goes down more slowly.',
   fact:['Breath runs out 3 times as fast here: in 16 trials it fell after 25 seconds on average and fainted after 29. At real speed fainting takes over a minute.','It bleeds little, the lack of air brings it down. How long the oxygen lasts is a guess.']},
  {id:'spine',name:'Bullet to the spine',...armed([['Normal',0,0]],[{s:.7,...HIT}],{place:'spine',angle:180,seconds:14}),thumb:1.6,
   look:'Its legs are gone at once and it never gets up again. The arms work and it stays conscious.',
   fact:['In all 16 trials it fell at once and never got up. A knife reaches the spine only from behind, a .22 cannot break the bone.']},
  {id:'brain',name:'Bullet to the brain',...armed([['Normal',0,0]],[{s:.7,...HIT}],{place:'brain',seconds:8}),thumb:1.2,
   look:'All muscles let go at the same time and it drops where it stands.',
   fact:['In all 16 trials it fell at once. The bullet does not throw the head back, its push is small.',BULLETS]},
  {id:'groin',name:'Knife to the femoral artery',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:7,place:'groin',bleeds:10,seconds:36}),thumb:5,
   look:'The wound looks small but the blood goes fast. First it gets weak, then it staggers and falls.',
   fact:['Blood runs 10 times as fast here: in 16 trials it fell after 24 seconds on average. In reality it takes minutes.',BLOOD]}]];
// The same wound in other bodies. Weapons are for grown-ups only.
const BESIDE=(...who)=>who.map((w,i)=>[WHO[w],0,(i-(who.length-1)/2)*1.5,0,w]);
const OTHERS=['Old and heavy bodies hit',[
  {id:'knife-bodies',name:'Knife to the belly, three bodies',...armed(BESIDE(1,5,6),[{s:.7,...HIT}],{each:[[0,7],[1,7],[2,7]],place:'belly',seconds:12,view:'three'}),thumb:2.2,
   look:'The same knife for all three. Every hand goes to the wound, and in the heavy ones part of the blade stays in the fat.',
   fact:['Harm of the same knife to the belly: old 45%, 110 kg 30%, 180 kg 26%. The thickness of the fat comes from measurements (7 mm at a body mass index of 22, 36 mm at 34), how much it slows the knife is a guess.','In trials from 16 sides none of them fell and every hand was on the wound. On a large belly the arm reaches around it.']},
  {id:'spear-bodies',name:'Spear to the belly, three bodies',...armed(BESIDE(0,1,6),[{s:.7,...HIT}],{each:[[0,9],[1,9],[2,9]],place:'belly',seconds:14,view:'three'}),thumb:3.2,
   look:'The normal and the old one go down after two seconds. The one of 180 kg stays up.',
   fact:['Falls in trials from 16 sides: normal 16, old 16, 110 kg fat 2, 180 kg fat none. After 30 seconds 11 of the normal and 1 of the old ones stood.','A muscular body of 110 kg fell 16 times out of 16: it is the fat that protects, not the weight.']},
  {id:'limp-bodies',name:'Shot in the leg while walking, three bodies',...armed(BESIDE(1,4,5),[{s:-.3,type:'walk',id:0,angle:0,power:1.2},{s:-.3,type:'walk',id:1,angle:0,power:1.2},{s:-.3,type:'walk',id:2,angle:0,power:1.2},{s:3.2,...HIT},...[0,1,2].map(id=>({s:14,type:'walk',id,angle:0,power:0}))],{each:[[0,1],[1,1],[2,1]],place:'lthigh',seconds:16,view:'three'}),thumb:5,
   look:'All three are shot in the left thigh while walking. Whoever has all the weight on that leg falls, the others stop or limp on.',
   fact:['Falls in 16 trials: normal 1, old 11, 110 kg muscular 6, 110 kg fat 9, 180 kg fat 13. A weak or heavy body cannot catch the failing leg with its next step.','Whoever is weak or very heavy does not try to walk on with a wound this bad, but stops. That limit is a guess.']},
  {id:'carotid-old',name:'Carotid artery, normal and old',...armed(BESIDE(0,1),[{s:.7,...HIT}],{each:[[0,7],[1,7]],place:'carotid',bleeds:5,seconds:32,view:'three'}),thumb:14,
   look:'The same wound. The old one has less blood, so it falls and faints sooner.',
   fact:['Blood runs 5 times as fast. Average of 16 trials: normal falls at 19 seconds and faints at 26. Old falls at 10 and faints at 18.','Old men were measured to have about a quarter less blood (4.7 against 6.2 litres). That they also stand a fifth less blood loss is a guess.']}]];
// Clothes on fire. Grown-ups only.
const HEAT='When skin blisters is measured: 8.4 joules per square centimetre (NBSIR 77-1236). The heat of the clothes, the limit for deep burns, how long the legs hold and when smoke makes it faint are guesses.';
const PANIC='Flailing arms and the rhythm of the panic are asked of the muscles, so that part is close to a ready-made motion. The steps, the fall, the rolling and that flames go out against the floor come from the physics.';
const FIRE=['Fire',[
  {id:'fire',name:'Clothes on fire',...burns([['Normal',0]]),thumb:8.2,
   look:'First it tries to beat the fire out. As the flames climb it panics and runs with flailing arms, then its legs give way and it thrashes on the floor. The clothes themselves are not drawn.',
   fact:['In trials from 16 sides, set alight at the trouser leg, it fell after 9 seconds on average. After 30 seconds 60% of its skin had blistered and 19% was burnt deeply. If nobody puts it out it faints after about 50 seconds.','Every part of the cloth burns on its own, the fire spreads upwards and uses the cloth up. A place pressed to the floor, under water or beaten by a hand gets no air and goes out.',PANIC,HEAT]},
  {id:'run-or-roll',name:'Running and rolling',...burns([['Runs',-1],['Rolls',1]],{rolls:[false,true]}),thumb:5.6,
   look:'Both catch fire at the trouser leg at the same time. The one who rolls smothers the flames against the floor and tries to get up, the one who runs keeps burning.',
   fact:['In trials from 16 sides the one who rolls was out after 6 seconds on average with hardly any burnt skin. The one who runs had 60% blistered.','In 1126 real clothing fires most people first ran and next beat the flames with their hands (Buchbinder, NBSIR 81-2386). So a character left to itself runs.',PANIC,HEAT]},
  {id:'all-over',name:'On fire all over',...burns([['Normal',0]],{place:'all',seconds:45}),thumb:4.4,
   look:'It panics at once, runs a few steps and collapses. The smoke takes its breath and in the end it faints.',
   fact:['In trials from 16 sides it fell after 6 seconds on average and fainted after 38 (14 of them within 60 seconds). If it rolls it is out after 13 seconds on average, but 36% of its skin still blisters.',PANIC,HEAT]},
  {id:'water',name:'Water on the flames',...burns([['Normal',0]],{place:'all',water:5.7,seconds:20}),thumb:4,
   look:'After five seconds on fire all over, water is poured on it. The fire goes out, it shivers and holds its arms away from its body.',
   fact:['Wet cloth does not catch fire again. The water itself is not drawn. The pain of the burns stays and the skin is blistered.','Burn shock itself takes hours and is not part of this.',HEAT]},
  {id:'fire-bodies',name:'Three bodies on fire',...burns([['Old',-1.6,1],['110 kg fat',0,5],['180 kg fat',1.7,6]]),thumb:7,
   look:'Old, 110 kg and 180 kg catch fire together. Choose rolling below and the one of 180 kg has trouble turning over.',
   fact:['In trials from 16 sides, set alight at the trouser leg, they fell after 9.5-10.4 seconds on average, much the same for all three. Rolling put out the old one and the 110 kg one in 7 seconds. The one of 180 kg was still burning after 30 seconds, with 44% of its skin blistered.','The old one rolls a little too nimbly.',PANIC,HEAT]}]];
export const GROUPS=[
 ['Falling and getting up',[
  {id:'getup',name:'Getting up from the back',...live(all([0,1,2]),{angle:0,power:150,seconds:16,view:'cross'}),thumb:3.6,
   look:'Pushed hard, they fall on their backs. They sit up, push with their hands, crouch and stand.',
   fact:['They get up with a neural network, which is the standard here. It works on top of the hand-written way up and corrects the muscles at every moment. Thrown down 48 times each on a flat floor, got up within 20 seconds and stood for three, hand-written and neural network: normal 34 and 45, old 26 and 42, drunk 32 and 41.','A body on its side or front rolls over to get up. The old one is a little too nimble once it sits.',MEASURED]},
  {id:'network',name:'Neural network and hand-written',...live([{who:0,ground:3},{who:0,ground:3,way:LIKE}],{angle:90,power:140}),thumb:8,
   look:'Both in mud. The one with the neural network gets up and stays up. The hand-written one gets up and falls again.',
   fact:['Thrown down from 24 sides with two strengths, got up within 20 seconds and stood for three, hand-written and network, of 48 each: in mud 16 and 45, in snow 5 and 23, on flat ground 34 and 45. In the conditions it was trained for, the network got up and stayed up in 67 percent of 3648 falls, the first network in 61, the hand-written one in 49.','An example that looks good, there are pushes the network makes worse.',MEASURED]},
  {id:'balanced-stance',name:'Balanced stance after rising',...live([{who:0,way:HAND},{who:0,way:LIKE}],{angle:45,power:140}),thumb:3,
   look:'With the balanced stance the body moves its feet to the nearest comfortable place once it is up and does not cross its legs.',
   fact:['Both use the hand-written way up. The neural network, the standard, always has the balanced stance. Fell again within 10 seconds of getting up: normal from 271 to 192 (1152 falls), old from 178 to 115, drunk from 234 to 167 (384 falls each).','An example that looks good, some turn out the other way.',MEASURED]},
  {id:'floor-rest',name:'Resting on the floor',...live(all([0,1,2]),{angle:45,power:145,seconds:24}),thumb:3,
   look:'Whoever cannot get up tires, lies down to rest and tries again once the strength is back. Watch the drunk one.',
   fact:['The drunk one gives up and rests from about second 9 and gets up around second 16.']}]],
 VITAL,
 ['Staying up after a push',[
  {id:'catch',name:'Catching itself with arms and steps',...live([{who:0,catches:false},{who:0}],{angle:45,power:95,seconds:9}),thumb:1.1,
   look:'The same push. The one that catches itself swings its arms, leans its trunk back into it, steps wider and stays up.',
   fact:['Stayed up after 144 pushes of 25-100 N·s to the chest, off and on: normal 97 and 122, old 68 and 79, drunk 44 and 77, 110 kg fat 90 and 107, 110 kg muscular 100 and 117, 180 kg 89 and 112. With pushes not used for tuning, normal 99 and 126.','An example that looks good. It is on by default on this page and can be switched off under Change. More than 60 N·s from the side or slightly from the front still often brings it down. Pushed from behind, the feet stay too wide for 2-3 seconds.']},
  {id:'feet-together',name:'Feet back together',...live(all([0,1,2]),{angle:135,power:60,seconds:10}),thumb:1,
   look:'Legs left wide after a push come together once things are calm. The drunk one does not bother.',
   fact:['It has a price: the normal character fell 12 times more in 288 pushes.',MEASURED]}]],
 ['Different bodies',[
  {id:'weight',name:'Weight and muscle',...live(all([4,5,6]),{angle:90,power:162,view:'side'}),thumb:2.6,
   look:'The same push for all three. The ones of 110 kg are up after 5 seconds, the one of 180 kg after 10.',
   fact:['In 192 pushes from all sides 110 kg fat fell 91 times and 110 kg muscular 68 times. Got up within 14 seconds and stayed up, hand-written and network: 110 kg fat 22 and 34 of 41, 110 kg muscular 20 and 24 of 35. For the fat one the network is better, for the muscular one the difference may be chance. Given 40 seconds, 180 kg with the network got up and stood for three seconds in 170 of 181 falls.','110 kg fat also falls less once it is up: after 192 hard pushes it fell again 49 times instead of 143. The one of 180 kg sometimes cannot get up within 40 seconds. This is an example where they are quick.',MEASURED]},
  {id:'network-heavy',name:'The neural network in a heavy body',...live([{who:4},{who:4,way:LIKE}],{angle:45,power:160}),thumb:3.5,
   look:'Both are muscular bodies of 110 kg. The one with the network gets up and stays up, the hand-written one falls again as soon as it is up.',
   fact:['Got up and stood for three seconds, hand-written and network: 110 kg muscular 18 and 24 of 35, 110 kg fat 25 and 34 of 41. A small count, both differences may be chance. A heavy body sometimes throws both legs into the air while getting up.',MEASURED]}]],
 ['Walking',[
  {id:'walking',name:'Three bodies walking',...live(all([0,1,5]),{how:'walk',power:1.3,seconds:20,view:'side'}),thumb:3,
   look:'The same way and speed. The normal one walks upright and swings its arms, the old one is slow and bent, the heavy one walks with its feet apart. You can change speed and direction while they walk.',
   fact:['Asked for 1.4 m/s; a person, this version and the one before: speed 1.39, 1.40 and 1.22 m/s, 112, 111 and 118 steps a minute, both feet on the ground for 23, 29 and 37 percent of the time, trunk leaning forward by 1.2, 3.6 and 3.2 degrees. The person is one walk from the CMU recordings.','No recording is played: the muscles try to follow an average curve, where the foot goes and the balance are worked out from the body at that moment, and there is no hidden force. In the same 576 trials 550 stayed up, 543 with the version before. In eight directions at four speeds all bodies but the drunk one stayed up in all 32 trials, the drunk one in 7.','Asked for 1.4, 110 kg fat stays at 1.25 m/s and the old one does not get much above 1. At low speed the foot still lands with the knee bent too far. While walking it took a push of 15 N·s 71 times out of 72, 30 N·s 48 times and 60 N·s 8 times. It does not walk in snow or mud.','Walking curves: 100STYLE (doi.org/10.5281/zenodo.8127870), Ian Mason, Sebastian Starke, Taku Komura, CC BY 4.0 (creativecommons.org/licenses/by/4.0), changed by averaging.']},
  {id:'drunk-walking',name:'The drunk one tries to walk',...live(all([2]),{how:'walk',power:1,seconds:30}),thumb:4,
   look:'It sways, falls, gets up and tries to walk again.',
   fact:['In eight directions at four speeds it stayed up for twelve seconds in 7 of 32 trials.']}]],
 // Nobody pushes, strikes or burns a child here, in no scenario and by no choice on the page.
 ['Children',[
  {id:'children-rise',name:'Children getting up',...live(all([7,9,0]),{how:'rise',young:true,view:'cross'}),thumb:3,
   look:'2 years, 5 years and a grown-up lie on the floor and get up. Nobody is pushed.',
   fact:['A child has a head as large as in life. From 3 years on the bones have their real proportions too and the muscles are 1.15 times as strong. The neural network was not trained with bodies of children, and the two-year-old sometimes needs a second try.']},
  {id:'children-walking',name:'Children walking',...live(all([7,9,0]),{how:'walk',young:true,power:.8,seconds:20,view:'side'}),thumb:3,
   look:'All three are asked for the same way and speed. Short legs step more often.',
   fact:['A first try: walking with the body of a child was tested only on flat ground, at this speed and for ten seconds. It was not tuned.']}]],
 ['Ground',[
  {id:'ground',name:'Snow, mud and water',...live([1,3,5].map(ground=>({who:0,ground})),{angle:180,power:120}),thumb:5,
   look:'The same body, the same push, three kinds of ground. Feet, hands and trunk sink in and leave prints in snow and mud.',
   fact:['Thrown down from 24 sides with two strengths, got up within 20 seconds and stood for three, hand-written and neural network, of 48 each: snow 5 and 23, mud 16 and 45, sand 18 and 46, water 44 and 46, ice 12 and 26. From deep snow neither got up.','How firm snow and mud are is a guess, not measured.',MEASURED]},
  {id:'swimming',name:'Deep snow and swimming',...live([9,7,8].map(ground=>({who:0,ground})),{angle:225,power:110}),thumb:5,
   look:'Snow up to the chest, water up to the chest and water over its head. Whoever cannot reach the bottom paddles to keep its head above water.',
   fact:['In water up to the chest, 47 falls: hand-written got up and stayed up in 26, neural network in 31. Neither ever got up from snow up to the chest. The stroke is not a ready-made motion, only the drag and lift of the water carry the body. It cannot move ahead, does not tire and does not drown. An example that looks good.',MEASURED]}]],
 ['Holding on',[
  {id:'rise-rail',name:'Getting up with a rail',...crowd([['With a rail',0,0,45]],[{s:0,type:'wake',id:0,holds:true}],{how:'rise',thing:1,lies:[0],seconds:12,view:'three'}),thumb:3.2,
   look:'It lies next to a rail. Its hand looks for the rail, closes around it and helps it up.',
   fact:['Work in progress, and an example that looks good. Asked to hold on from the first try, the bodies often lose the rail and fall back: of 72 tries with a rail or a pole 22 ended on the feet after 16 seconds. By themselves they hold on only after a try has failed.']},
  {id:'side-rail',name:'Side rail',...live(all([0,1,2]),{bar:1,angle:90,power:80,seconds:10}),thumb:0.8,
   look:'Thrown sideways, they grab the rail beside them with one hand.',
   fact:['In 144 trials the normal character stayed up 68 times without a rail and 115 times with it. A hand holds 400 N at most, beyond that it slides along the bar and brakes.',MEASURED]},
  {id:'front-rail',name:'Front rail',...live(all([0,1,2]),{bar:2,angle:180,power:80,seconds:10}),thumb:0.8,
   look:'Pushed from behind, they grab the rail in front with both hands.',
   fact:['In 144 trials the normal character stayed up 68 times without a rail and 92 times with a front rail.',MEASURED]},
  {id:'pole',name:'Pole',...live(all([0,1,2]),{bar:3,angle:135,power:90,seconds:10}),thumb:0.9,
   look:'They grab the pole with one hand and stay up. Without it the same push brings down the old and the drunk one.',
   fact:['In 144 trials the normal character stayed up 68 times without a pole and 93 times with it. An example that looks good: pushed straight from the side the hand soon lets go. A hand holds 400 N at most.',MEASURED]},
  {id:'train-brake',name:'Braking train',...live(all([0,1,2]),{how:'brake',bar:1,angle:90,power:2,seconds:10}),thumb:2.6,
   look:'No push: the train they stand in brakes. Thrown off balance, they hold on to the rail.',
   fact:['The train stops from 5 m/s and the strength is how hard it brakes. Take the rail away under Change to see the difference.']},
]],
 ['Collisions',[
  {id:'bump',name:'Pushed into somebody',...crowd([['Pushed',0,0],['Standing',-.8,.04,90]],[{s:0,type:'push',id:0,main:true}]),thumb:.5,
   look:'Only the green one is pushed and it topples the purple one. Change side and strength, or touch one of them to push it there.',
   fact:['Two bodies in one world: touching, pushing and toppling use the same contact as the floor, equal and opposite. Pushed with 160 N·s from 16 sides, the first fell 12 times and the one it hit 6 times.','An example that looks good.']},
  {id:'walk-into',name:'Walking into somebody',...crowd([['Walking',0,0],['Standing',-1.8,0,90]],[{s:0,type:'walk',id:0,angle:0,main:true},{s:5,type:'walk',id:0,angle:0,power:0}],{how:'walk',power:1.3}),thumb:3.4,
   look:'The walker does not see who is in front, bumps into them, looks for its balance and falls.',
   fact:['At 1.2 m/s from 16 sides the walker fell 6 times, the one standing never.']},
  {id:'head-on',name:'Head-on collision',...crowd([['From the left',-3,.08,180],['From the right',0,0]],[{s:0,type:'walk',id:0,angle:180,main:true},{s:0,type:'walk',id:1,angle:0,main:true},{s:4,type:'walk',id:0,angle:180,power:0},{s:4,type:'walk',id:1,angle:0,power:0}],{how:'walk',power:1.2,seconds:10}),thumb:2.4,
   look:'Both walk into each other, stop and stay on their feet.',
   fact:['At 1.2 m/s neither fell in 16 trials. They do not see each other.']},
  {id:'trip',name:'Tripping over somebody',...crowd([['Walking',0,0],['Unconscious',-1.8,-1,90]],[{s:-.4,type:'push',id:1,angle:90,power:170},{s:-.2,type:'faint',id:1},{s:1,type:'walk',id:0,angle:0,main:true},{s:6,type:'walk',id:0,angle:0,power:0}],{how:'walk',power:1.2,seconds:16}),thumb:4.3,
   look:'Somebody lies unconscious in the way. The walker does not see them, steps on them, trips and falls.',
   fact:['In 16 trials the walker fell 4 times and stood at the end in 15.']},
  {id:'pile',name:'Falling onto somebody',...crowd([['Falls',0,0],['Lies',-.8,0,135]],[{s:0,type:'push',id:0,main:true},{s:7/12,type:'wake',id:1}],{power:165,seconds:16,lies:[1]}),thumb:.6,
   look:'The purple one already lies on the floor. Only the green one is pushed and falls onto it. The one below waits until nothing lies on it, then gets up.',
   fact:['In 16 trials, each with the lower one turned another way, 12 of the fallen and 11 of those below stood after 25 seconds. An example that looks good. Whoever is below waits for 6 seconds at most and then tries in spite of the weight.']},
  {id:'under-180',name:'Under 180 kg',...crowd([['180 kg',0,0,0,6],['Lies',-.8,0,157.5]],[{s:0,type:'push',id:0,main:true},{s:7/12,type:'wake',id:1}],{power:165,seconds:18,lies:[1]}),thumb:.6,
   look:'The normal one already lies on the floor and only the one of 180 kg is pushed. Can the one below get out from under it and stand up?',
   fact:['The push grows with the weight. In 16 trials, each with the lower one turned another way, 12 of the heavy ones and 11 of those below stood after 25 seconds. An example that looks good.']},
  {id:'domino',name:'Five in a row',...crowd([0,1,2,3,4].map(i=>[`${i+1}.`,-i*.5,.03*(i%2)]),[{s:0,type:'push',id:0,main:true}],{power:165,seconds:14}),thumb:1.6,
   look:'Only the last one is pushed. How far does the row topple?',
   fact:['With 60 cm between them the first fell 16 times in 16 trials, the others 1, 2, 1 and 0 times. Here they are 50 cm apart, an example that looks good.']}]],
 ['Blows',[
  {id:'strike',name:'Strike and see',...crowd([['Normal',0,0]],[{s:0,type:'blow',main:true}],{how:'blow',place:'chest',blow:'kick',angle:45,power:100,seconds:8,view:'three'}),thumb:.45,
   look:'Choose the place, the side, the strength and the kind of blow. Touch the body to strike exactly there.',
   fact:['The kind is how long the strength takes to arrive: club 0.01, punch 0.03, kick 0.1, shove 0.2 seconds. A short blow also loosens the muscles where it lands, a long one only pushes. The body does the rest with its own muscles and balance, no reaction is ready-made.','A light part cannot take all of a hard blow: a hand gets at most 28 and a foot 42 N·s. Struck at the chest from the side, the arm is in the way and takes the blow. A very short blow to the shin does not bend the knee, it slides the leg.']},
  {id:'knees',name:'Behind the knees',...crowd([['Normal',0,0]],[{s:0,type:'blow',main:true}],{how:'blow',place:'knees',blow:'kick',angle:180,power:55,seconds:9,view:'side'}),thumb:.35,
   look:'Struck behind both knees at once, they bend and the body goes down. With the strength at 40 it catches itself.',
   fact:['In 16 trials the knees bent by 123 degrees on average at most (40 N·s to each knee), and by 32 when only one was struck.','An example that looks good.']},
  {id:'blow-walking',name:'Struck while walking',...crowd([['Normal',0,0]],[{s:0,type:'walk',id:0,angle:0,power:1.2},{s:2.5,type:'blow',main:true},{s:7,type:'walk',id:0,angle:0,power:0}],{how:'blow',place:'chest',blow:'punch',angle:90,power:60,seconds:13}),thumb:2.9,
   look:'Struck from the side while walking. It falls, gets up and walks on.',
   fact:['50 N·s to the chest from 16 sides: 8 fell, 12 stood at the end. After a hard blow it stops walking and looks for its balance for 1.5 seconds.']}]],
 ['Joints',[
  {id:'touch',name:'Touch and push',src:'bench',seconds:20,thumb:0,
   look:'Touch the body anywhere to push it there. The details show how far every joint bends.',fact:['This body does not get up after a fall.']},
  {id:'faint',name:'Fainting',src:'bench',event:'faint',seconds:8,thumb:2,
   look:'It loses consciousness all at once and drops where it stands.',fact:[]},
  {id:'stairs',name:'Falling down the stairs',src:'bench',scene:1,event:'push',seconds:8,thumb:2.6,
   look:'Pushed from the top of the stairs: what do the joints do on the steps?',fact:[]},
  {id:'weightless',name:'Weightless',src:'bench',event:'float',seconds:12,thumb:5,
   look:'No gravity and unconscious. Arms and legs settle into their resting pose.',fact:[]}]],
 // Below a line of their own in the list, for grown-up bodies only.
 ['Holding a weapon',[
  {id:'armed',name:'Armed character',...holds(FACING,SHOOT),thumb:1.75,
   look:'Choose a weapon and touch a place on the target: it aims there and shoots or strikes by itself.',
   fact:['The weapon is a body of its own with its own weight, fixed to the palm. The arms ask for the pose that finds the aim and the eye corrects what is left. The bullet goes where the muzzle really points at that moment.',RECOIL,'How hard club and sword hit follows from the speed they reach in the swing, 14 m/s counts as usual (a guess). In trials from 16 sides every weapon hit the body it aimed at 16 times out of 16, and nobody fell from shooting.','Aiming and swinging are written as joint angles to ask for, so there the motion itself is ready-made. Recoil, weight and balance are physics.']},
  {id:'recoil',name:'Recoil side by side',...holds([['Shotgun',0,-1.5],['.44 Magnum',0,0],['9 mm',0,1.5]],[0,1,2].flatMap(id=>[{s:-.2,type:'aim',id,to:[-9,1.4,(id-1)*1.5]},{s:2.2,type:'shoot',id,main:true}]),{brings:[6,3,1],seconds:8,view:'three'}),thumb:2.3,
   look:'All three shoot at nothing. With the handguns wrist and muzzle rise, with the shotgun the stock pushes the shoulder. Watch it in slow motion.',
   fact:[RECOIL,'The muzzle rises by about 8 degrees with 9 mm, 16 with .44 and 3 with the shotgun. The shotgun pushes the trunk back by 5 cm. There is no ready-made recoil motion, the push on the weapon passes through hand and arm into the trunk.']},
  {id:'club-swing',name:'Club to the head',...holds([['Club',0,0,180],['Target',1.1,0]],SHOOT,{weapon:10,place:'head',seconds:14}),thumb:1.6,
   look:'It draws the club back, swings and brings it down on the head. The one it hits faints.',
   fact:['The tip reaches about 20 m/s. Whatever the hit gives to the target, the club and the arm get back the other way.']},
  {id:'duel',name:'Two armed, face to face',...holds([['Early',0,0,180],['Late',3,0]],[{s:-.2,type:'aim',id:0,who:1},{s:.1,type:'aim',id:1,who:0},{s:1,type:'shoot',id:0,main:true},{s:1.9,type:'shoot',id:1,main:true}],{brings:[3,1]}),thumb:2.2,
   look:'Both aim, one shoots first. Both are hit, go down and lose their guns.',
   fact:['Whoever falls, faints or can no longer use the arm drops the weapon. It falls to the floor and stays there.']}]],
 ['Weapons and wounds',[
  {id:'weapons',name:'Shooting range',...armed([['Normal',0,0]],[{s:.7,...HIT}],{place:'lthigh',angle:45,seconds:12}),thumb:.66,
   look:'Choose a weapon and touch the body to hit it there. Then press Walk and see how it moves.',
   fact:['A weapon gives two things: a push, and harm where it hits. The harm weakens the muscles there and hurts. The buckling knee, the hanging arm, the collapse and the limp follow from that. The first flinch depends on the place and the way of the bullet. Flinching, clutching the wound and bending over it are asked of the muscles, nothing pushes from outside.','The pain fades slowly, the harm stays. Every wound bleeds at its own rate. Heart, carotid artery, windpipe, spine, brain and femoral artery each behave differently, and what lies under the place you touch is hit. With a very bad leg it does not walk, with a worse one it does not get up.',BULLETS,'Handguns and the knife are drawn larger than life so they can be seen.']},
  {id:'calibers',name:'Three calibers side by side',...armed([['.22',0,-1.3],['9 mm',0,0],['Shotgun',0,1.3]],[{s:.7,...HIT}],{each:[[0,0],[1,1],[2,6]],place:'chest',angle:0,seconds:12,view:'three'}),thumb:1.7,
   look:'All three are shot in the same place at the same time. No bullet throws anybody back: .22 makes it flinch, 9 mm makes it step back, the shotgun takes its legs away.',
   fact:['Shotgun and .308 to the chest brought it down after about one second in all 16 trials. .22 and 9 mm to the belly brought nobody down.',BULLETS]},
  {id:'limp',name:'Shot in the leg while walking',...armed([['Normal',0,0]],[{s:-.3,type:'walk',id:0,angle:0,power:1.2},{s:3.2,...HIT},{s:14,type:'walk',id:0,angle:0,power:0}],{place:'lthigh',seconds:16}),thumb:10,
   look:'A 9 mm hits its left thigh while it walks. The leg buckles, it staggers, a hand goes to the wound and it limps on.',
   fact:['The limp is not a ready-made motion: it stands on the hurt leg for a shorter time, the step gets shorter and the trunk leans to that side. With a wound this bad the speed drops from 1.20 to 0.79 m/s.','Depending on where in the stride it is hit it sometimes falls: once in 16 trials. You can change the weapon and where the bullet comes from.']},
  {id:'knife-belly',name:'Knife to the belly',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:7,place:'belly',seconds:12}),thumb:1.9,
   look:'The knife pushes little but the body reacts strongly: it folds over the wound and its hands go there.',
   fact:['Nobody fell in 16 trials. A spear to the belly brought down all 16 after about 2 seconds, and 13 of them got up later.','The push of knife and spear comes from stabbing measurements with people, the harm is a guess.']},
  {id:'sword-leg',name:'Sword to the leg',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:8,place:'lthigh',angle:315,seconds:14,view:'three'}),thumb:3,
   look:'The sword cuts the thigh. The leg no longer carries, the body staggers, a hand goes to the wound and in the end it falls.',
   fact:['It fell in all 16 trials, after 1.6 seconds on average, and 11.5 seconds later 3 of them stood. A sword swung straight from the left meets the hand that hangs in front of the thigh.']},
  {id:'club-head',name:'Blow to the head with a club',...armed([['Normal',0,0]],[{s:.7,...HIT}],{weapon:10,place:'head',angle:270,seconds:16,view:'three'}),thumb:1.1,
   look:'A hard blow to the head knocks it out. Some seconds later it comes to and gets up.',
   fact:['It fainted in all 16 trials, and 11.5 seconds later all of them stood.']}]],
 OTHERS,
 FIRE];
// The best of every kind, first in the list. They stand in their own groups too.
export const PICKS=['getup','domino','network','heart','under-180','train-brake','swimming','run-or-roll','duel','trip'];
export const HARM='Holding a weapon';
// What there is to do with a touch in `Build your own`, and what can stand in front of everybody
// as `crowd_thing` in wasm/src/crowd.rs counts it.
export const TOOLS={hit:'Push or strike',weapon:'Shoot or stab',armed:'Give a weapon',fire:'Set on fire',walk:'Walk'};
export const THINGS=['Nothing','Side rail','Front rail','Pole','Wall','Crate','Car'];
export const FREE={id:'build',name:'Build your own',...crowd([['Normal',0,0]],[],{how:'free',tool:'hit',blow:'shove',weapon:1,held:1,shooter:0,power:80,speed:1.1,angle:0,reacts:'run',ground:0,thing:0,placed:'row',seconds:60,view:'three'}),
  look:'An empty stage. Choose what a touch does and touch a body. Add up to five bodies, a ground and something to hold on to at the side.',
  fact:['Nothing happens until you do something. Everything here runs in one world, so they bump into each other and share the ground.','Many combinations were never measured, such as a crowd in deep snow or fire in the water.']};
export const ALL=[...GROUPS.flatMap(([group,list])=>list.map(s=>({...s,group}))),FREE];

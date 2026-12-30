// Puts the laboratory into a folder that opens on its own: target/laboratory, ready to publish.
// Run ./run.sh --build first.
import {cp,mkdir,readFile,readdir,rm,writeFile} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import {dirname,join} from 'node:path';
const web=new URL('../web/',import.meta.url),out=new URL('../target/laboratory/',import.meta.url);
await rm(out,{recursive:true,force:true});await mkdir(out,{recursive:true});
const copy=part=>cp(new URL(part,web),new URL(part,out),{recursive:true});
for(const part of ['index.html','lab','vendor','bodies.js','model.js','grounds.js','eye.js'])await copy(part);
const text=async file=>(await readFile(new URL(file,web))).toString('base64');
// The published page may not serve .wasm or .bin files, so the bytes travel in a script.
await writeFile(new URL('core.js',out),`// The physics (core/ in the repository) and the weights of the standard way up, see scripts/bundle.mjs.
const bytes=s=>Uint8Array.from(atob(s),c=>c.charCodeAt(0));
export const load=async()=>(await WebAssembly.instantiate(bytes(PHYSICS),{})).instance.exports;
export const network=async()=>bytes(WEIGHTS);
const WEIGHTS='${await text('getup-net.bin')}';
const PHYSICS='${await text('yatmaz.wasm')}';
`);
// The licences of everything inside travel with it.
const root=new URL('../',import.meta.url),{packages,resolve}=JSON.parse(execFileSync('cargo',['metadata','--locked','--format-version','1','--filter-platform','wasm32-unknown-unknown'],{cwd:root,maxBuffer:1<<28}));
const node=new Map(resolve.nodes.map(n=>[n.id,n])),used=new Set(),visit=id=>{if(used.has(id))return;used.add(id);for(const d of node.get(id).deps)if(d.dep_kinds.some(k=>k.kind===null))visit(d.pkg)};
visit(packages.find(p=>p.name==='yatmaz-wasm').id);
const parts=[await readFile(new URL('LICENSE',root),'utf8'),await readFile(new URL('THIRD_PARTY.md',root),'utf8'),'three.js\n\n'+await readFile(new URL('node_modules/three/LICENSE',root),'utf8')],seen=new Map();
for(const p of packages.filter(p=>used.has(p.id)&&p.source)){
  const at=dirname(p.manifest_path),files=(await readdir(at)).filter(f=>/^(licen[cs]e|copying|notice|unlicense)/i.test(f)&&!/\.(rs|html)$/.test(f));
  const texts=await Promise.all(files.map(f=>readFile(join(at,f),'utf8').catch(()=>'')));
  const key=texts.join('\n\n');seen.set(key,[...seen.get(key)||[],`${p.name} ${p.version} (${p.license})`]);
}
for(const [t,names] of seen)parts.push(names.join('\n')+'\n\n'+t);
await writeFile(new URL('licences.txt',out),parts.join('\n\n'+'='.repeat(80)+'\n\n'));
console.log('target/laboratory is ready');

// Loads the physics. scripts/bundle.mjs replaces this file with one that carries the bytes.
export const load=async()=>(await WebAssembly.instantiateStreaming(fetch('yatmaz.wasm'),{})).instance.exports;
// The weights of the way up. Without them the one written by hand is used.
export const network=async()=>{
  try{const r=await fetch('getup-net.bin');return r.ok?new Uint8Array(await r.arrayBuffer()):null}catch{return null}
};

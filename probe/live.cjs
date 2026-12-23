'use strict';
const fs = require('node:fs');
const path = require('node:path');
const MAX_AGE = 12000;
const labels = {
 MENU:'Main Menu', SINGLE:'Singleplayer', MULTI:'Multiplayer',
 SURVIVAL:'Survival', CREATIVE:'Creative', ADVENTURE:'Adventure', SPECTATOR:'Spectator',
 PEACEFUL:'Peaceful', EASY:'Easy', NORMAL:'Normal', HARD:'Hard', HARDCORE:'Hardcore',
 OVERWORLD:'Overworld', NETHER:'Nether', END:'The End', CUSTOM:'Custom dimension'
};
function parse(text, now=Date.now()) {
 const fields = text.trim().split('|');
 if(fields.length!==8) return null;
 const [schema,session,stamp,version,kind,mode,difficulty,dimension]=fields;
 if(schema!=='1'||!/^([a-f0-9-]{36})$/.test(session)||!/^\d{13}$/.test(stamp)||Math.abs(now-Number(stamp))>MAX_AGE||
 !/^[a-zA-Z0-9.+_-]{1,40}$/.test(version)||
 !['MENU','SINGLE','MULTI'].includes(kind)||
 !['-','SURVIVAL','CREATIVE','ADVENTURE','SPECTATOR'].includes(mode)||
 !['-','PEACEFUL','EASY','NORMAL','HARD','HARDCORE'].includes(difficulty)||
 !['-','OVERWORLD','NETHER','END','CUSTOM'].includes(dimension)) return null;
 if(kind==='MENU' && [mode,difficulty,dimension].some(v=>v!=='-')) return null;
 return {session,stamp:Number(stamp),version,kind,mode,difficulty,dimension};
}
function status(s) {
 return [labels[s.kind],labels[s.mode],labels[s.difficulty],labels[s.dimension],s.version==='unknown'?null:s.version].filter(Boolean).join(' | ');
}
function list(root=process.env.LOCALAPPDATA, now=Date.now(), scope=null) {
 const dir=scope || path.join(root,'HMCL-Steam-Bridge','PresenceProbe','live');
 let names;
 try{names=fs.readdirSync(dir)}catch(e){if(e.code==='ENOENT') return [];throw e}
 return names.filter(n=>/^\d+\.state$/.test(n)).flatMap(name=>{
  try{
   const file=path.join(dir,name);
   if(fs.statSync(file).size>1024)return [];
   const s=parse(fs.readFileSync(file,'utf8'),now);
   return s?[{...s,pid:Number(name.split('.')[0])}]:[];
  }catch{return []}
 });
}
module.exports={parse,status,list,MAX_AGE};

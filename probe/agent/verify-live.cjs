'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {spawn}=require('node:child_process');
const live=require('../live.cjs');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
async function main(){
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'presence-fixture-'));
 const control=path.join(root,'control');
 fs.writeFileSync(control,'MENU');
 const child=spawn('java',['-javaagent:minecraft-presence-agent.jar','-cp','fixture-classes','net.minecraft.client.Minecraft',control],{env:{...process.env,LOCALAPPDATA:root},stdio:'inherit'});
 let exited=false;
 const exit=new Promise((resolve,reject)=>{child.once('error',reject);child.once('exit',(code)=>{exited=true;resolve(code)})});
 try{
  const wait=async(expected)=>{
   const end=Date.now()+15000;
   while(Date.now()<end){
    assert(!exited,'Fixture exited early');
    const rows=live.list(root);
    if(rows.length===1&&live.status(rows[0])===expected) return rows[0];
    await pause(200);
   }
   throw Error('Missing state: '+expected);
  };
  const start=await wait('Main Menu');
  fs.writeFileSync(control,'SINGLE');
  assert.equal((await wait('Singleplayer | Survival | Normal | Nether')).session,start.session);
  fs.writeFileSync(control,'MULTI');
  await wait('Multiplayer | Creative | Hard | Nether');
  fs.writeFileSync(control,'MENU');
  await wait('Main Menu');
  fs.writeFileSync(control,'STOP');
  assert.equal(await exit,0);
  assert.deepEqual(live.list(root),[]);
  const old='1|00000000-0000-0000-0000-000000000000|'+(Date.now()-60000)+'|1.21.1|MENU|-|-|-';
  assert.equal(live.parse(old),null);
  console.log('JAVA AGENT LIVE PASS');
 }finally{
  if(!exited){child.kill();await exit.catch(()=>{})}
  fs.rmSync(root,{recursive:true,force:true});
 }
}
main().catch(e=>{console.error(e);process.exitCode=1});

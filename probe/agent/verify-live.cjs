'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {spawn}=require('node:child_process');
const live=require('../live.cjs');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
async function main(){
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'presence fixture '));
 const scope=path.join(root,'scope');fs.mkdirSync(scope);
 const control=path.join(root,'control');
 fs.writeFileSync(control,'MENU');
 const env={...process.env,LOCALAPPDATA:root,HMCL_STEAM_PRESENCE_DIR:scope,JAVA_TOOL_OPTIONS:'"-javaagent:'+path.resolve('minecraft-presence-agent.jar')+'"'};
 const otherControl=path.join(root,'other');
 fs.writeFileSync(otherControl,'MENU');
 const other=spawn('java',['-cp','fixture-classes','net.minecraft.client.Minecraft',otherControl],{env,stdio:'inherit'});
 const otherExit=new Promise((resolve,reject)=>{other.once('error',reject);other.once('exit',resolve)});
 const childEnv={...env};delete childEnv.HMCL_STEAM_PRESENCE_DIR;delete childEnv.JAVA_TOOL_OPTIONS;
 const child=spawn('java',['-javaagent:'+path.resolve('minecraft-presence-agent.jar')+'=steam:'+scope,'-cp','fixture-classes','net.minecraft.client.Minecraft',control],{env:childEnv,stdio:'inherit'});
 let exited=false;
 const exit=new Promise((resolve,reject)=>{child.once('error',reject);child.once('exit',(code)=>{exited=true;resolve(code)})});
 try{
  const wait=async(expected)=>{
   const end=Date.now()+15000;
   while(Date.now()<end){
    assert(!exited,'Fixture exited early');
    const rows=live.list(root,Date.now(),scope);
    if(rows.length===1&&live.status(rows[0])===expected) return rows[0];
    await pause(200);
   }
   throw Error('Missing state: '+expected);
  };
  const start=await wait('Main Menu | 26.3');
  fs.writeFileSync(control,'SINGLE');
  assert.equal((await wait('Singleplayer | Survival | Normal | Nether | 26.3')).session,start.session);
  fs.writeFileSync(control,'MULTI');
  await wait('Multiplayer | Creative | Hard | Nether | 26.3');
  fs.writeFileSync(control,'MENU');
  await wait('Main Menu | 26.3');
  fs.writeFileSync(control,'STOP');
  assert.equal(await exit,0);
  assert.deepEqual(live.list(root,Date.now(),scope),[]);
  assert.deepEqual(live.list(root),[]);
  fs.writeFileSync(otherControl,'STOP');
  assert.equal(await otherExit,0);
  const old='1|00000000-0000-0000-0000-000000000000|'+(Date.now()-60000)+'|1.21.1|MENU|-|-|-';
  assert.equal(live.parse(old),null);
  console.log('JAVA AGENT LIVE PASS');
 }finally{
  if(!exited){child.kill();await exit.catch(()=>{})}
  if(other.exitCode===null){other.kill();await otherExit.catch(()=>{})}
  fs.rmSync(root,{recursive:true,force:true});
 }
}
main().catch(e=>{console.error(e);process.exitCode=1});

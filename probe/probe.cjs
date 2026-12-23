'use strict';
const SteamUser = require('steam-user');
const { LoginSession, EAuthTokenPlatformType } = require('steam-session');
const { authenticate, cache } = require('./auth.cjs');
const { randomInt } = require('node:crypto');
const fs = require('node:fs');
const readline = require('node:readline/promises');
const path = require('node:path');
const live = require('./live.cjs');
const APP = 1085660,
  MOD = '15299646357117112540';
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const offline = process.argv.includes('--self-test');
const background = process.argv[2] === 'background';
const scope = background ? process.env.HMCL_STEAM_PRESENCE_DIR : null;
const gamePid = background ? Number(process.env.HMCL_STEAM_PRESENCE_PID) : null;
const handedOff = background && process.env.HMCL_STEAM_LAUNCH_MODE === 'explorer';
const backgroundSource = handedOff ? 'steam shortcut (detached)' : 'direct bridge';
function stopped() {
  return background && (!scope || !fs.existsSync(scope) || fs.existsSync(path.join(scope,'stop')));
}
const gap = offline ? 0 : 20000;
const out = path.join(__dirname, 'report-' + Date.now() + '-' + process.pid + '.json');
const log = {
  source: 'manual friend observation',
  target: APP,
  token: '#RichStatus',
  rounds: [],
  stage: 'consent',
};
const c = new SteamUser({
  autoRelogin: false,
  dataDirectory: null,
  enablePicsCache: true,
  renewRefreshTokens: process.argv[2] !== 'login',
});
const login = new LoginSession(EAuthTokenPlatformType.SteamClient, {
  machineFriendlyName: 'Minecraft Presence Test',
});
let muted = false;
const output = new (require('node:stream').Writable)({
  write(data, enc, cb) {
    if (!muted) process.stdout.write(data);
    cb();
  },
});
const rl = readline.createInterface({
  input: process.stdin,
  output,
  terminal: !!process.stdin.isTTY,
  historySize: 0,
});
let done = false,
  busy = false,
  active = false,
  round;
function collectDiagnostics() {
  if(!background || !scope)return;
  const read=(name)=>{
    try {const value=fs.readFileSync(path.join(scope,name),'utf8').trim();return /^[a-zA-Z0-9_.+$-]{1,180}$/.test(value)?value:null}catch{return null}
  };
  const next={hook:read('presence-hook'),gameAgentArgument:process.env.HMCL_STEAM_PRESENCE_ARG,agents:[]};
  try{
    const pids=new Set(fs.readdirSync(scope).filter(n=>/^\d+\.(bootstrap|diagnostic|state)$/.test(n)).map(n=>n.split('.')[0]));
    for(const pid of pids)next.agents.push({pid:Number(pid),bootstrap:read(pid+'.bootstrap'),sampler:read(pid+'.diagnostic')});
  }catch{}
  if(next.hook || next.agents.length || !log.diagnostics)log.diagnostics=next;
}
function save() {
  collectDiagnostics();
  if (!offline) fs.writeFileSync(out, JSON.stringify(log, null, 2));
}
function sendActivity(id) {
  c.gamesPlayed([{ game_id: id, game_extra_info: 'Minecraft' }], false);
}
function sendStatus(status) {
  c.uploadRichPresence(APP, { steam_display: '#RichStatus', status });
}
function clear() {
  if (active && c.steamID) {
    try {
      c.uploadRichPresence(APP, {});
    } catch {}
    try {
      c.gamesPlayed([], false);
    } catch {}
  }
  active = false;
}
function finish(result) {
  if (done) return;
  done = true;
  abort.abort();
  try {
    login.cancelLoginAttempt();
  } catch {}
  clear();
  try {
    c.logOff();
  } catch {}
  if(background && result==='GAME_EXITED' && !log.updates?.length) result='GAME_EXITED_WITHOUT_STATE';
  log.result = result;
  if (offline) return;
  try {
    save();
    console.log('\n' + result + '  ' + path.basename(out));
  } catch {
    console.log(result, '报告无法保存，请换到可写目录');
  }
  rl.close();
  setTimeout(() => process.exit(result === 'ERROR' ? 1 : 0), 1800);
}
function error(e) {
  log.eresult = Number(e?.eresult) || null;
  finish('ERROR');
}
function verdict(rows) {
  if (!rows.every((x) => x.match)) return 'UPDATES_NOT_CONFIRMED';
  if (!rows.every((x) => x.title === 'Minecraft')) return 'TITLE_CHANGED';
  return rows.some((x) => x.extra) ? 'EXTRA_TEXT' : 'BOTH_OBSERVED';
}
async function test() {
  if (done || busy) return;
  busy = true;
  log.stage = 'license';
  if (!c.ownsApp(APP)) return finish('LICENSE_NOT_CONFIRMED');
  console.log('已连接。请好友展开电脑端好友列表。测试中不要启动其他游戏。');
  await pause(offline ? 0 : 5000);
  for (const [kind, id] of [
    ['GameMod', MOD],
    ['App', String(APP)],
  ]) {
    if (done) return;
    if (c.playingState?.blocked) return finish('OTHER_SESSION_PLAYING');
    round = { kind, id, observations: [], events: [] };
    log.rounds.push(round);
    log.stage = kind;
    save();
    console.log('\n测试 ' + kind + '，请好友读出实际游戏名及状态行。');
    active = true;
    sendActivity(id);
    await pause(offline ? 0 : 5000);
    for (const word of ['MENU', 'SURVIVAL']) {
      if (done) return;
      const code = word + ' ' + randomInt(10000, 100000);
      sendStatus(code);
      console.log('已请求更新。等待 20 秒再记录，勿将预期数字告诉好友。');
      await pause(gap);
      if (done) return;
      let data;
      while (!data && !done) {
        const s = (
          await rl.question(
            '游戏名 1=Minecraft 2=Destiny 2 3=其他 0=无，空格后填看到的五位数字。有多余文字再加 +。例如 1 12345 或 2 或 0，输入 r 重发：',
          )
        ).trim();
        if (done) return;
        if (s === 'r') {
          sendStatus(code);
          continue;
        }
        data = /^([0123])(?:\s+(\d{5}))?\s*(\+)?$/.exec(s);
      }
      if (done) return;
      round.observations.push({
        title: ['none', 'Minecraft', 'Destiny 2', 'other'][+data[1]],
        word,
        match: data[2] === code.slice(-5),
        extra: !!data[3],
      });
      save();
    }
    round.result = verdict(round.observations);
    console.log(kind, round.result);
    clear();
    save();
    if (round.result === 'BOTH_OBSERVED') break;
    if (kind === 'GameMod') {
      console.log('清除状态，等待 30 秒后进行普通 App 对照。');
      await pause(offline ? 0 : 30000);
    }
  }
  if (!done) {
    log.stage = 'complete';
    finish(
      log.rounds.some((x) => x.result === 'BOTH_OBSERVED')
        ? 'BOTH_OBSERVED'
        : 'NOT_CONFIRMED',
    );
  }
}
async function watch() {
  if (done || busy) return;
  busy=true;
  log.stage='live';
  log.source=background?backgroundSource:'java agent';
  log.updates=[];
  if(!c.ownsApp(APP))return finish('LICENSE_NOT_CONFIRMED');
  if(!background) {
  console.log('等待 Minecraft Java Agent。请在 HMCL 实例的 JVM 参数中添加以下参数（只需设置一次）：');
  console.log('"-javaagent:'+path.join(__dirname,'minecraft-presence-agent.jar')+'"');
  console.log('启动对应实例。Ctrl+C 可结束测试。');
  }
  const deadline=Date.now()+600000;
  let session=null,last=null,lastSent=0;
  while(!done){
    if(background)collectDiagnostics();
    const entries=live.list(undefined, Date.now(), scope).filter(s=>!background || s.pid===gamePid);
    if(entries.length>1)return finish('MULTIPLE_GAME_SESSIONS');
    const sample=entries[0];
    if(!sample){
      if(session)return finish('GAME_EXITED_OR_UNRESPONSIVE');
      if(Date.now()>deadline)return finish('AGENT_NOT_FOUND');
    }else{
      if(!session){
        session=sample.session;
        if(c.playingState?.blocked)return finish('OTHER_SESSION_PLAYING');
        active=true;
        sendActivity(String(APP));
        await pause(2000);
        if(done)return;
      }
      if(sample.session!==session)return finish('GAME_SESSION_CHANGED');
      const value=live.status(sample);
      if(value!==last || Date.now()-lastSent>=45000){
        sendStatus(value);
        lastSent=Date.now();
        if(value!==last){
          console.log(value);
          log.updates.push({at:new Date().toISOString(),status:value});
          if(log.updates.length>500)log.updates.shift();
          save();
          last=value;
        }
      }
    }
    await pause(1000);
  }
}
const abort = new AbortController();
async function ask(prompt, secret = false, signal = abort.signal) {
  if (signal.aborted) throw Error('Cancelled');
  if (!secret) return rl.question(prompt, { signal });
  process.stdout.write(prompt);
  muted = true;
  try {
    return await rl.question('', { signal });
  } finally {
    muted = false;
    process.stdout.write('\n');
  }
}
async function main() {
  if (offline) return selftest();
  if (process.platform !== 'win32') {
    console.error('Windows required');
    process.exit(1);
  }
  const store = cache();
  const command = process.argv[2] || 'live';
  if (command === 'logout') {
    store.remove();
    console.log('本地登录缓存已清除。');
    rl.close();
    return;
  }
  if (
    !['login', 'test', 'live', 'background'].includes(command) ||
    (!background && (!process.stdin.isTTY || !process.stdout.isTTY))
  ) {
    console.error('Run in a Windows terminal: node probe.cjs [live|test|login|logout]');
    process.exit(1);
  }
  if(background){
    log.source=backgroundSource;
    log.launch = {mode: handedOff ? 'explorer' : 'direct',
      ...(handedOff ? {parent: process.env.HMCL_STEAM_WORKER_PARENT,
        shortcutPid: Number(process.env.HMCL_STEAM_SHORTCUT_PID),
        inheritedActivity: process.env.HMCL_STEAM_INHERITED_ACTIVITY} : {})};
    log.stage='background';
    log.gamePid=gamePid;
    collectDiagnostics();
    if(!scope || !path.isAbsolute(scope) || !Number.isSafeInteger(gamePid) || gamePid<=0 || stopped())return finish('INVALID_SESSION');
    setInterval(()=>{if(stopped())finish('GAME_EXITED')},500);
  }
  let token;
  try {
    token = store.read();
  } catch {
    console.warn('无法解密缓存，请重新登录。');
  }
  if (command === 'test' || command === 'live') {
    console.log(
      '关闭游戏和旧探针。Steam 可以保持登录。独立会话可能显示 Destiny 2、累计时长或影响其他会话。',
    );
    if ((await ask('接受并开始？输入 YES：')).trim() !== 'YES')
      return process.exit(0);
  }
  if(background && !token)return finish('LOGIN_REQUIRED');
  if (token && !background) {
    const choice = (
      await ask('回车复用已保存的登录，输入 1 切换账号，0 退出：')
    ).trim();
    if (choice === '1') token = null;
    else if (choice !== '') return process.exit(0);
  }
  const cached = !!token;
  const method = cached
    ? null
    : (await ask('1 账号密码  2 扫码登录  0 退出：')).trim();
  if (!cached && !['1', '2'].includes(method)) return process.exit(0);
  const loginTimer = setTimeout(() => finish('TIMEOUT'), 600000);
  let saved = cached ? token : null;
  function persist(value) {
    if (done || saved === value) return;
    try {
      store.write(value);
      saved = value;
      console.log('登录状态已通过 Windows DPAPI 保存。');
    } catch {
      console.warn('加密保存失败，本次仍可使用。不会明文保存。');
    }
  }
  c.on('refreshToken', (value) => {
    token = value;
    persist(value);
  });
  c.on('error', (e) => {
    if (cached && log.stage === 'logon') {
      console.warn('缓存登录失败。如已失效，请重新运行并输入 1 切换账号。');
    }
    error(e);
  });
  c.on('disconnected', () => finish('DISCONNECTED'));
  c.once('loggedOn', () => {
    if (done) return;
    persist(token);
    if (command === 'login') return finish('LOGIN_OK');
    log.stage = 'ownership';
    c.setPersona(SteamUser.EPersonaState.Online);
  });
  if (command === 'test' || command === 'live' || background) {
    c.on('playingState', (blocked, app) => {
      if (round) round.events.push({ blocked, app });
      if(background){ log.events ??= []; log.events.push({blocked,app}); }
      if (blocked) finish('OTHER_SESSION_PLAYING');
    });
    c.once('ownershipCached', () => {
      if(command === 'live' || background){clearTimeout(loginTimer);watch().catch(error)}
      else test().catch(error);
    });
  }
  function connect() {
    if (done) return;
    log.stage = 'logon';
    console.log('正在建立独立会话…');
    c.logOn({ refreshToken: token, logonID: randomInt(1, 2147483647) });
  }
  if (cached) return connect();
  log.stage = method === '1' ? 'credentials' : 'qr';
  const guard = new AbortController();
  login.once('error', error);
  login.once('timeout', () => finish('LOGIN_TIMEOUT'));
  login.once('authenticated', () => {
    guard.abort();
    if (done) return;
    token = login.refreshToken;
    console.clear();
    connect();
  });
  if (method === '2')
    console.log(
      '仅用 Steam 手机应用扫描本机二维码并核对请求。不要分享二维码。',
    );
  try {
    await authenticate(login, method, ask, guard.signal);
  } catch (e) {
    if (!guard.signal.aborted) throw e;
  }
}
rl.on('SIGINT', () => finish('CANCELLED'));
process.on('SIGINT', () => finish('CANCELLED'));
async function selftest() {
  const assert = require('node:assert/strict');
  const S = require('steam-user/protobufs/generated/_load.js');
  const frames = [];
  Object.assign(c, {
    steamID: { getSteamID64: () => '0' },
    _playingAppIds: [],
    _connection: { send: (b) => frames.push(b) },
  });
  c.ownsApp = (id) => id === APP;
  c.logOff = () => {};
  let count = 0;
  const print = console.log;
  console.log = () => {};
  rl.question = async () => {
    const b = frames.at(-1);
    const status = S.CMsgClientRichPresenceUpload.decode(
      b.subarray(8 + b.readUInt32LE(4)),
    ).rich_presence_kv.toString();
    return (++count <= 2 ? '2 ' : '1 ') + status.match(/\d{5}/)[0];
  };
  await test();
  assert.equal(log.rounds[0].result, 'TITLE_CHANGED');
  assert.equal(log.rounds[1].result, 'BOTH_OBSERVED');
  assert.equal(frames.length, 10);
  for (let i = 0; i < 10; i++) {
    let b = frames[i],
      n = b.readUInt32LE(4),
      h = S.CMsgProtoBufHeader.decode(b.subarray(8, 8 + n)),
      p = b.subarray(8 + n);
    if (i % 5 === 0 || i % 5 === 4) {
      let v = S.CMsgClientGamesPlayed.decode(p).games_played;
      assert.equal(v.length, i % 5 === 0 ? 1 : 0);
      if (v.length) {
        assert.equal(v[0].game_id.toString(), i === 0 ? MOD : String(APP));
        assert.equal(v[0].game_extra_info, 'Minecraft');
      }
    } else assert.equal(h.routing_appid, APP);
  }
  print('OFFLINE PASS');
  process.exit(0);
}
main().catch((e) => {
  if (offline) {
    console.error(e);
    process.exit(1);
  }
  if (!done) error(e);
});

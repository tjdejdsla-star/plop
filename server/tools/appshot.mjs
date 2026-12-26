// plop 화면 찍기 하나로 (plopfix-341 전후 사진 → capture-1210 영상·가리기·누른 자리·자막까지).
// 찍은 것은 drafts 에 plop 결과가 저절로 알아보는 이름으로 둔다: 전후 사진은 결과 맨 위에 나란히, 영상은 '보여 줄 것' 맨 앞에.
// 쓰는 법은 `node appshot.mjs -h`.
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, existsSync, readFileSync, writeFileSync, statSync, mkdirSync } from 'node:fs';
import { tmpdir, homedir } from 'node:os';
import { join, resolve, dirname, basename } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const HELP = `plop 화면 찍기 — 사진(전·후)과 짧은 영상을 한 도구로.

  사진  node appshot.mjs <drafts>/플롭-<일번호> 전|후 "<화면 이름>" <어디서> <대상> [옵션]
  영상  node appshot.mjs <drafts>/플롭-<일번호> 영상  "<장면 이름>" <어디서> <대상> [옵션]
  보기  node appshot.mjs 보기 <주소 또는 html[#조각]> [옵션]   찍어 두지 않고 웹 화면을 열어 결과를 글로만
        (크롬 개발 도구 MCP 대신. 주소·제목·콘솔·네트워크 오류는 늘. --w 1280 --h 800 이 기본)
        --w 를 적지 않으면 창 폭을 320~1440 으로 바꿔 가며 겹치고 넘치고 잘린 곳도 재 준다. 폭마다 따로 부르지 않아도 된다
        --js "식"        열고 나서 돌린 값(JSON). --steps 의 js 걸음도 값을 하나씩 보여 줌
        --fixture workbench  로컬 web/index.html을 예시 작업으로 열기. 임시 브라우저를 쓰며 실제 서버에는 연결하지 않음
        --text 1500      화면 글자(innerText) 앞부분
        --perf           속도: DOMContentLoaded·load·LCP·CLS(ms), DOM 수, JS 메모리, 레이아웃 횟수
        --png 파일.png   화면 사진 한 장(Read 로 연다. drafts 결과에는 안 붙음)
        --steps "click #저장; wait 500; js document.title"   누르며 확인(아래 영상 걸음과 같음)

  어디서·대상
    web  <주소 또는 html[#조각]>   크롬을 몰래 띄워 찍음. --w 430 --h 932 --dpr 2, 열고 나서 --js "코드", --wait 1500 (--theme dark 면 어둡게)
    sim  [가상 아이폰 이름·번호]    켜 둔 가상 아이폰(앱을 빌드해 켠 뒤). 켜진 기기가 하나면 비워도 됨, 여럿이면 이름을 적는다
    mac  <앱 이름>                  맥 앱 창 하나만(다른 창·바탕화면은 안 담김)
    file <그림·영상 파일>           이미 찍은 것을 plop 이름으로(가리기·자막도 됨)

  영상 옵션
    --secs 6                 녹화 길이(최대 20초). 움직임 하나가 보일 만큼만 짧게
    --steps "걸음; 걸음"      녹화하면서 차례로 할 것
        모두   wait 800(ms)
        web    click 120,300 | click #저장 | type 글 | key Enter | scroll 400 | url 주소 | js 코드
        sim    url plop://… (simctl openurl) | launch <번들 id> [인자…] | tap x,y | swipe x1,y1,x2,y2 | type 글 (자리는 점 단위, 쉼표나 빈칸으로)
               (tap·swipe·type 은 가상 아이폰 누르기 도구 axe 가 있을 때만. 없으면 url·launch 인자로 화면을 연다)
               plop 앱 자체를 누를 땐 진짜 plop 에 붙은 기기 말고 시험용(가짜) 서버에 붙인 기기에서만. 진짜에 붙은 기기는 찍기만 한다
               Mac 이 바쁘면 누름이 늦게 들어갈 수 있으니 누른 뒤 wait 를 넉넉히(1500 이상)
        mac    open <앱 이름이나 주소>
    --cap "0,2,처음 화면; 2,6,눌렀을 때"   자막(시작초,끝초,글). 짧게
    --taps off               누른 자리 동그라미 끄기(web·sim 에서 누른 곳은 저절로 보임)
  사진·영상 공통
    --mask "x,y,w,h; …"      가릴 칸(흐리게+모자이크). 0~1 이면 화면 비율, 그보다 크면 web 은 CSS 픽셀, sim 은 pt, mac 은 창 안 pt
    --from 0                 (file 영상) 이 초부터 자르기

  만드는 것
    사진  플롭-<번호>-전-<화면 이름>.jpg · 플롭-<번호>-후-<화면 이름>.jpg  (이름이 같으면 한 쌍)
    영상  플롭-<번호>-영상-<장면 이름>.mp4 + 확인용 장면 띠 drafts/.장면/….jpg (Read 로 열어 본다)
  찍은 것은 '보여 줄 것:' 에 따로 적지 않아도 plop 이 결과에 붙인다. 내 차례 확인을 부탁하면 '볼 것' 칸에 영상 경로를 적는다.
  개인정보·비밀이 보이면 예시 자료로 바꿔 찍거나 --mask 로 가린다.`;

const say = (code, msg) => { (code ? console.error : console.log)(msg); process.exit(code); };
const args = process.argv.slice(2);
if (!args.length || args.includes('-h') || args.includes('--help')) say(0, HELP);
if (process.env.CODEX_SANDBOX)   // 브라우저도 가상 아이폰도 켜지지 않는다. 까닭을 찾아 헤매지 않게 다시 부르는 법을 말한다
  say(3, 'Codex 의 샌드박스 안에서는 화면을 볼 수 없어요. 같은 명령을 sandbox_permissions "require_escalated" 로 다시 부르세요. 화면을 또 볼 때도 처음부터 그렇게 부르면 돼요.');
const LOOK = args[0] === '보기';   // cli-1217 찍어 두지 않고 웹을 열어 글로만 (chrome-devtools MCP 대신 쓰는 짧은 명령)
const opt = {};
if (LOOK && args.includes('--perf')) { opt.perf = '1'; args.splice(args.indexOf('--perf'), 1); }   // 값 없이 쓰는 칸
for (let i = args.length - 2; i >= (LOOK ? 2 : 4); i--) if (args[i].startsWith('--')) { opt[args[i].slice(2)] = args[i + 1]; args.splice(i, 2); }
const EVERY = LOOK && opt.w === undefined && opt.h === undefined;   // 폭을 정하지 않고 보면 다른 폭에서도 재 본다
if (LOOK) { if (EVERY) { opt.w = 1280; opt.h = 800; } opt.dpr ??= 1; }
const [prefix0, when0, name0, how, what] = LOOK ? ['.', '보기', '보기', 'web', args[1]] : args, home = p => p.replace(/^~(?=\/)/, homedir());
const prefix = resolve(home(String(prefix0 || ''))).normalize('NFC'), when = String(when0 || '').normalize('NFC');
const name = String(name0 || '').normalize('NFC').replace(/[\/\\:*?"<>|.\x00-\x1f]+/g, ' ').trim().slice(0, 24);
const VIDEO = when === '영상';
if (LOOK && !what) say(2, '쓰는 법: node appshot.mjs 보기 <주소 또는 html> [--js "식"] [--text 1500] [--perf] [--png 파일.png]  (자세히: -h)');
if (!LOOK && (!/\/플롭-\d+$/.test(prefix) || !/^(전|후|영상)$/.test(when) || !name || !['web', 'sim', 'mac', 'file'].includes(how) || (how !== 'sim' && !what)))
  say(2, '쓰는 법: node appshot.mjs <drafts>/플롭-<일번호> 전|후|영상 "<이름>" web|sim|mac|file <대상>  (자세히: -h)');
const num = (k, d, lo = 0, hi = 100000) => { const n = Number(opt[k] ?? d); if (!(n >= lo && n <= hi)) say(2, '--' + k + ' 값이 이상해요'); return n; };
const tmp = mkdtempSync(join(tmpdir(), 'appshot-'));
process.on('exit', () => { if (process.env.APPSHOT_KEEP) return console.error('임시 자리: ' + tmp); try { rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } catch {} });
const run = (cmd, a, t = 60000) => execFileSync(cmd, a, { encoding: 'utf8', timeout: t, stdio: ['ignore', 'pipe', 'pipe'] });
const sleep = ms => new Promise(r => setTimeout(r, ms));
const errText = e => String(e.stderr || e.message || e).trim().slice(0, 200);

// shot-1211(549·552·548) 웹은 폰·넓은 화면 두 장, 콘솔 오류 모으기, 2초마다 마지막 화면, plop 전용 브라우저 자리
const { lstatSync, renameSync } = await import('node:fs');
const plopData = process.env.PLOP_DATA || join(dirname(fileURLToPath(import.meta.url)), '..', 'data');
const shots = process.env.PLOP_SHOTS || join(plopData, 'shots');
const jobNo = (prefix.match(/플롭-(\d+)$/) || [])[1];
const consoleErr = [], reqUrl = new Map();   // b6-1211(1008) 네트워크 실패 주소
let nameTag = '';

// ---- 영상 다듬기 도우미(clip.swift)는 처음 한 번 묶어 두고 쓴다
const here = dirname(fileURLToPath(import.meta.url));
function clipBin() {
  const srcFile = join(here, 'capture', 'clip.swift'), bin = join(here, 'capture', '.bin', 'clip');
  if (!existsSync(srcFile)) say(3, '영상 도우미 원본이 없어요: ' + srcFile);
  if (!existsSync(bin) || statSync(bin).mtimeMs < statSync(srcFile).mtimeMs) {
    mkdirSync(dirname(bin), { recursive: true });
    try { run('/usr/bin/xcrun', ['swiftc', '-O', '-suppress-warnings', srcFile, '-o', bin + '.new'], 240000); run('/bin/mv', ['-f', bin + '.new', bin]); }
    catch (e) { say(3, '영상 도우미를 준비하지 못했어요(Xcode 필요): ' + errText(e)); }
  }
  return bin;
}
function clip(a) {
  let r;
  try { r = run(clipBin(), a, 180000); } catch (e) { r = String(e.stdout || ''); if (!r) say(3, '영상을 다듬지 못했어요: ' + errText(e)); }
  const j = JSON.parse(r.trim().split('\n').pop() || '{}');
  if (j.error) say(3, j.error);
  return j;
}
const masks = String(opt.mask || '').split(';').map(s => s.split(',').map(Number)).filter(v => v.length === 4 && v.every(n => Number.isFinite(n) && n >= 0));

// ---- 가상 아이폰 고르기: 새로 만들지도 켜지도 않는다(켜는 건 앱을 빌드해 띄운 쪽의 몫). 켜진 것 중에서만.
function pickSim() {
  let devs = [];
  try { devs = Object.values(JSON.parse(run('/usr/bin/xcrun', ['simctl', 'list', 'devices', '-j'])).devices).flat(); }
  catch (e) { say(3, '가상 아이폰 목록을 읽지 못했어요: ' + errText(e)); }
  const on = devs.filter(d => d.state === 'Booted');
  if (what && what !== 'booted') {
    const d = devs.find(x => x.udid === what || x.name === what);
    if (!d) say(3, '「' + what + '」 가상 아이폰이 없어요. 켜진 것: ' + (on.map(x => x.name).join(', ') || '없음'));
    if (d.state !== 'Booted') say(3, '「' + d.name + '」 가 꺼져 있어요. 앱을 빌드해 켠 뒤 찍으세요.');
    return d;
  }
  if (on.length === 1) return on[0];
  if (!on.length) say(3, '켜진 가상 아이폰이 없어요. 앱을 빌드해 켠 뒤 찍으세요.');
  say(3, '켜진 가상 아이폰이 여럿이에요(' + on.map(x => x.name).join(', ') + '). 내가 켠 기기 이름을 sim 뒤에 적으세요.');
}

// ---- 맥 앱 창 찾기(창 번호·자리)
function macWindow() {
  const js = 'ObjC.import("CoreGraphics");JSON.stringify(ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(17,0))).filter(w=>w.kCGWindowLayer===0).map(w=>[w.kCGWindowNumber,w.kCGWindowOwnerName,w.kCGWindowBounds,w.kCGWindowOwnerPID]))';
  let list = [];
  try { list = JSON.parse(run('/usr/bin/osascript', ['-l', 'JavaScript', '-e', js])); } catch (e) { say(3, '창 목록을 읽지 못했어요: ' + errText(e)); }
  const area = b => b.Width * b.Height;
  const hit = list.filter(w => String(w[1] || '').toLowerCase() === what.toLowerCase()).sort((a, b) => area(b[2]) - area(a[2]))[0];
  if (!hit) say(3, '열려 있는 「' + what + '」 창이 없어요. 지금 보이는 앱: ' + [...new Set(list.map(w => w[1]))].join(', '));
  return { id: hit[0], b: hit[2], pid: hit[3] };
}
// 영상은 화면의 그 자리를 녹화하므로 먼저 그 앱을 앞으로(System Events 없이 NSRunningApplication 으로). 다른 창이 덮지 않게.
function macFront(pid) {
  try { run('/usr/bin/osascript', ['-l', 'JavaScript', '-e', `ObjC.import("AppKit");$.NSRunningApplication.runningApplicationWithProcessIdentifier(${Number(pid)}).activateWithOptions(2)`]); } catch {}
}
const NO_REC = '맥이 화면 찍기를 막고 있어요. 시스템 설정 > 개인정보 보호 및 보안 > 화면 및 시스템 오디오 녹음에서 plop 을 켜야 해요. 앱이 스스로 화면을 저장할 수 있으면 그것을 file 로 넣으세요.';

// ---- 걸음 나누기: ';' 뒤에 아는 낱말이 올 때만 자른다(js 코드 안의 ; 는 그대로)
const VERBS = 'wait|click|tap|type|key|scroll|url|js|launch|swipe|open';
const steps = String(opt.steps || '').split(new RegExp(';\\s*(?=(?:' + VERBS + ')\\b)')).map(s => s.trim()).filter(Boolean).map(s => {
  const m = s.match(/^(\S+)\s*([\s\S]*)$/); return { v: m[1], a: m[2].trim() };
});
for (const s of steps) if (!new RegExp('^(' + VERBS + ')$').test(s.v)) say(2, '모르는 걸음: ' + s.v + ' (쓸 수 있는 것: ' + VERBS.replace(/\|/g, ' ') + ')');
const xy = s => { const v = String(s).trim().split(/[\s,]+/).map(Number); return v.length >= 2 && v.every(Number.isFinite) ? v : null; };

const outPhoto = w => `${prefix}-${w}-${name}${nameTag}.jpg`;   // shot-1211 nameTag
const outVideo = `${prefix}-영상-${name}.mp4`;
if (!LOOK) mkdirSync(dirname(prefix), { recursive: true });

// 가리기 좌표: web 은 CSS 픽셀, mac 은 창 안 pt → 비율로 바꿔 넘기고(장면이 배율만큼 커서), sim 은 도우미가 pt 배율을 안다
let webBox = null, macBox = null;
function frac(m) {
  if (m.every(n => n <= 1)) return m;
  if (webBox) return [m[0] / webBox.w, m[1] / webBox.h, m[2] / webBox.w, m[3] / webBox.h];
  if (macBox) return [m[0] / macBox.Width, m[1] / macBox.Height, m[2] / macBox.Width, m[3] / macBox.Height];
  return m;
}
const unitFor = () => how === 'sim' ? 'auto' : '1';

if (LOOK) await look();
else if (VIDEO) await video();
else if (how === 'web' && opt.w === undefined && opt.h === undefined && !process.env.APPSHOT_ONE) {   // shot-1211(549) 폰·넓은 화면 두 장
  for (const [w, h, tag] of [[393, 852, ''], [1280, 800, ' 넓은 화면']]) { opt.w = w; opt.h = h; nameTag = tag; await photo(); }
} else await photo();
if (jobNo && how === 'web') {   // 콘솔 오류는 plop 이 결과 끝에 한 줄로. 고친 뒤 다시 찍은 화면은 새로 본 것만 남긴다
  const errs = [...new Set(consoleErr.filter(Boolean))], file = join(shots, 'console', jobNo + '.txt'), mark = ` (${name})`;
  let rest = [];
  try { rest = readFileSync(file, 'utf8').split('\n').filter(l => l && !l.endsWith(mark)); } catch {}
  const lines = when === '전' ? rest : [...rest, ...errs.map(e => e + mark)];
  try { mkdirSync(dirname(file), { recursive: true }); writeFileSync(file, lines.slice(0, 50).map(l => l + '\n').join('')); } catch {}
  if (errs.length) console.log('알림: 화면 콘솔 오류 ' + errs.length + '개 — ' + errs[0].slice(0, 160));
}
process.exit(0);

// =================================================================== 사진
async function photo() {
  const raw = join(tmp, 'raw.png');
  if (how === 'web') { const p = await openWeb(); await p.settle(); writeFileSync(raw, await p.png()); p.close(); }
  else if (how === 'sim') {
    const d = pickSim();
    try { run('/usr/bin/xcrun', ['simctl', 'io', d.udid, 'screenshot', raw]); } catch (e) { say(3, '가상 아이폰 화면을 찍지 못했어요: ' + errText(e)); }
  } else if (how === 'mac') {
    const w = macWindow(); macBox = w.b;
    try { run('/usr/sbin/screencapture', ['-x', '-o', '-l', String(w.id), raw]); } catch {}
    if (!existsSync(raw)) say(3, NO_REC);
  } else {
    const f = resolve(home(what));
    if (!existsSync(f) || !/\.(png|jpe?g|webp|heic|tiff?)$/i.test(f)) say(2, '그림 파일이 아니에요: ' + f);
    run('/usr/bin/sips', ['-s', 'format', 'png', f, '--out', raw]);
  }
  let src = raw;
  if (masks.length) {
    src = join(tmp, 'masked.png');
    clip(['image', raw, src, '--unit', unitFor(), ...masks.flatMap(m => ['--mask', frac(m).join(',')])]);
  }
  const out = outPhoto(when), jpg = join(tmp, 'out.jpg');
  run('/usr/bin/sips', ['-Z', '1600', '-s', 'format', 'jpeg', '-s', 'formatOptions', '82', src, '--out', jpg]);
  writeFileSync(out, readFileSync(jpg));   // sips 로 바로 쓰면 한글 이름이 자모로 풀려 저장된다
  console.log('찍음: ' + out + ' (' + Math.round(statSync(out).size / 1024) + 'KB). Read 로 열어 바뀐 곳이 보이는지 확인하세요.');
  if (when === '후') {
    if (!existsSync(outPhoto('전'))) console.log('알림: 「' + name + '」의 전 사진이 없어요. 새로 생긴 화면이 아니면 고치기 전 모습도 같은 이름으로 찍으세요.');
    else if (readFileSync(outPhoto('전')).equals(readFileSync(out))) console.log('알림: 전과 후가 똑같아요. 바뀐 곳이 보이는 화면을 열고(--js) 다시 찍으세요.');
  }
}

// =================================================================== 영상
async function video() {
  const secs = num('secs', 6, 1, 20), raw = join(tmp, 'raw.mp4'), taps = [];
  if (how === 'web') {
    const p = await openWeb();
    await p.settle();
    const frames = [];
    p.onFrame((data, ts) => { const f = join(tmp, 'f' + String(frames.length).padStart(5, '0') + '.jpg'); writeFileSync(f, Buffer.from(data, 'base64')); frames.push(ts + ' ' + f); });
    await p.cdp('Page.startScreencast', { format: 'jpeg', quality: 85, maxWidth: Math.round(p.w * p.dpr), maxHeight: Math.round(p.h * p.dpr), everyNthFrame: 1 });
    const t0 = Date.now() / 1000;
    await sleep(400);
    await webSteps(p, (at, pt) => taps.push([at - t0, pt[0] / p.w, pt[1] / p.h]));
    const left = secs - (Date.now() / 1000 - t0);
    if (left > 0) await sleep(left * 1000);
    await p.cdp('Page.stopScreencast');
    await sleep(150);
    p.close();
    if (!frames.length) say(3, '웹 화면을 녹화하지 못했어요.');
    // 장면 시각은 크롬 시계(초). 첫 장면이 0초. 누른 시각은 녹화 시작(t0) 기준이라 첫 장면이 늦게 온 만큼 당긴다.
    const shift = Math.max(0, Number(frames[0].split(' ')[0]) - t0);
    writeFileSync(join(tmp, 'frames.txt'), frames.join('\n'));
    clip(['frames', join(tmp, 'frames.txt'), raw, '--end', String(Math.max(1, secs - shift))]);
    for (const t of taps) t[0] = Math.max(0, t[0] - shift);
  } else if (how === 'sim') {
    const d = pickSim();
    const axe = ['/opt/homebrew/bin/axe', '/usr/local/bin/axe', join(homedir(), '.local/bin/axe')].find(existsSync);
    const rec = spawn('/usr/bin/xcrun', ['simctl', 'io', d.udid, 'recordVideo', '--codec=h264', '--force', raw], { stdio: ['ignore', 'ignore', 'pipe'] });
    let started = false, errs = '';
    rec.stderr.on('data', b => { errs += b; if (/Recording started/.test(errs)) started = true; });
    const killRec = () => { try { if (rec.exitCode === null) rec.kill('SIGINT'); } catch {} };
    process.prependListener('exit', killRec);
    for (let i = 0; i < 60 && !started && rec.exitCode === null; i++) await sleep(250);
    if (!started) { killRec(); say(3, '가상 아이폰 녹화를 시작하지 못했어요: ' + errs.trim().slice(0, 200)); }
    const t0 = Date.now() / 1000;
    let noAxe = false;
    for (const s of steps) {
      const at = Date.now() / 1000 - t0;
      try {
        if (s.v === 'wait') await sleep(Math.min(20000, Number(s.a) || 500));
        else if (s.v === 'url') run('/usr/bin/xcrun', ['simctl', 'openurl', d.udid, s.a], 20000);
        else if (s.v === 'launch') { const [b, ...rest] = s.a.split(/\s+/); run('/usr/bin/xcrun', ['simctl', 'launch', '--terminate-running-process', d.udid, b, ...rest], 30000); }
        else if (['tap', 'click', 'swipe', 'type'].includes(s.v)) {
          if (!axe) { noAxe = true; continue; }
          const v = xy(s.a);
          if (s.v === 'type') run(axe, ['type', s.a, '--udid', d.udid], 20000);
          else if (s.v === 'swipe' && v && v.length >= 4) run(axe, ['swipe', '--start-x', String(v[0]), '--start-y', String(v[1]), '--end-x', String(v[2]), '--end-y', String(v[3]), '--udid', d.udid], 20000);
          else if (!v || (s.v === 'swipe' && v.length < 4)) console.log('알림: 걸음 「' + s.v + ' ' + s.a + '」 자리를 못 읽어 건너뛰었어요(예: tap 200,420 · swipe 200,650,200,300).');
          else if (v) { run(axe, ['tap', '-x', String(v[0]), '-y', String(v[1]), '--udid', d.udid], 20000); taps.push([Math.max(at, Date.now() / 1000 - t0 - 0.15), v[0], v[1]]); }   // 누름은 도구가 끝날 무렵 일어난다
          await sleep(250);
        } else say(2, '가상 아이폰에서는 쓸 수 없는 걸음: ' + s.v);
      } catch (e) { console.log('알림: 걸음 「' + s.v + ' ' + s.a + '」 실패 — ' + errText(e)); }
    }
    const left = secs - (Date.now() / 1000 - t0);
    if (left > 0) await sleep(left * 1000);
    killRec();
    for (let i = 0; i < 80 && rec.exitCode === null; i++) await sleep(250);
    if (!existsSync(raw)) say(3, '가상 아이폰 녹화 파일이 없어요: ' + errs.trim().slice(0, 200));
    if (noAxe) console.log('알림: tap·swipe·type 은 가상 아이폰 누르기 도구(axe)가 없어 건너뛰었어요. url·launch 인자로 화면을 열어 찍으세요.');
  } else if (how === 'mac') {
    const w = macWindow(); macBox = w.b;
    macFront(w.pid);
    await sleep(700);
    const mov = join(tmp, 'raw.mov');
    const rec = spawn('/usr/sbin/screencapture', ['-x', '-v', '-k', '-V', String(secs), '-R', [w.b.X, w.b.Y, w.b.Width, w.b.Height].map(Math.round).join(','), mov], { stdio: 'ignore' });
    process.prependListener('exit', () => { try { if (rec.exitCode === null) rec.kill('SIGINT'); } catch {} });
    await sleep(600);
    for (const s of steps) {
      if (s.v === 'wait') await sleep(Math.min(20000, Number(s.a) || 500));
      else if (s.v === 'open') { try { run('/usr/bin/open', /^[a-z]+:\/\//i.test(s.a) ? [s.a] : ['-a', s.a], 20000); } catch (e) { console.log('알림: 열기 실패 — ' + errText(e)); } }
      else say(2, '맥 앱에서는 wait·open 만 쓸 수 있어요(창을 누르는 건 하지 않아요).');
    }
    for (let i = 0; i < (secs + 15) * 4 && rec.exitCode === null; i++) await sleep(250);
    if (rec.exitCode === null) { try { rec.kill('SIGINT'); } catch {} await sleep(1500); }
    if (!existsSync(mov) || statSync(mov).size < 1000) say(3, NO_REC);
    run('/bin/cp', [mov, raw]);
  } else {
    const f = resolve(home(what));
    if (!existsSync(f) || !/\.(mp4|mov|m4v)$/i.test(f)) say(2, '영상 파일(mp4·mov)이 아니에요: ' + f);
    run('/bin/cp', [f, raw]);
  }

  const a = ['video', raw, outVideo, '--max', String(how === 'file' ? 20 : secs), '--from', String(num('from', 0, 0, 3600)), '--unit', unitFor()];
  for (const m of masks) a.push('--mask', frac(m).join(','));
  if (opt.taps !== 'off') for (const t of taps) a.push('--tap', t.map(n => +n.toFixed(3)).join(','));
  if (opt.cap) a.push('--cap', opt.cap);
  const j = clip(a);
  const sheetDir = join(dirname(prefix), '.장면'), sheet = join(sheetDir, basename(outVideo).replace(/\.mp4$/, '.jpg'));
  mkdirSync(sheetDir, { recursive: true });
  try { clip(['sheet', outVideo, sheet, '--n', '4']); } catch {}
  console.log(`찍음: ${outVideo} (${j.seconds}초, ${j.width}×${j.height}, ${Math.round((j.bytes || 0) / 1024)}KB). plop 이 결과에 저절로 붙여요.`);
  if (existsSync(sheet)) console.log('확인: ' + sheet + ' 를 Read 로 열어 움직임이 담겼는지 보세요(왼쪽부터 시간 순서 4장).');
  if ((j.bytes || 0) > 40 * 1024 * 1024) console.log('알림: 영상이 커요. --secs 를 줄이세요.');
}

// 웹 걸음(영상·보기 같이 씀). onTap(누르기 직전 시각(초), [x, y]), onJs(걸음 번호, 값)
async function webSteps(p, onTap = () => {}, onJs = () => {}) {
  let n = 0;
  for (const s of steps) {
    const at = Date.now() / 1000;
    if (s.v === 'wait') await sleep(Math.min(20000, Number(s.a) || 500));
    else if (s.v === 'click' || s.v === 'tap') { const pt = await p.click(s.a); if (pt) onTap(at, pt); await sleep(250); }
    else if (s.v === 'type') await p.cdp('Input.insertText', { text: s.a });
    else if (s.v === 'key') await p.key(s.a);
    else if (s.v === 'scroll') await p.cdp('Input.dispatchMouseEvent', { type: 'mouseWheel', x: p.w / 2, y: p.h / 2, deltaX: 0, deltaY: Number(s.a) || 400 });
    else if (s.v === 'url') await p.nav(s.a);
    else if (s.v === 'js') onJs(++n, await p.js(s.a));
    else say(2, '웹에서는 쓸 수 없는 걸음: ' + s.v);
  }
}

// =================================================================== 보기 (cli-1217)
// 결과는 짧은 글로만: 일 AI 가 읽는 양을 줄이려고 값마다 길이를 자른다.
async function look() {
  const cut = (v, n) => { const t = typeof v === 'string' ? v : JSON.stringify(v); return t === undefined ? 'undefined' : t.length > n ? t.slice(0, n) + ' …(' + t.length + '자)' : t; };
  const p = await openWeb();
  await sleep(num('wait', 800, 0, 20000));
  await webSteps(p, undefined, (i, v) => console.log('js' + i + ': ' + cut(v, 2000)));
  if (opt.js) console.log('js: ' + cut(await p.js(opt.js), 4000));
  const head = await p.js('[location.href, document.title, document.querySelectorAll("*").length]');
  console.log('주소: ' + head[0] + '\n제목: ' + (head[1] || '(없음)') + ' · 요소 ' + head[2] + '개 · 크기 ' + p.w + '×' + p.h);
  if (opt.text) console.log('글:\n' + cut(await p.js('document.body ? document.body.innerText : ""'), num('text', 1500, 1, 20000)));
  if (opt.perf) {
    const v = await p.js(`new Promise(ok => {
      const n = performance.getEntriesByType('navigation')[0] || {}, r = { dcl: Math.round(n.domContentLoadedEventEnd || 0), load: Math.round(n.loadEventEnd || 0), lcp: null, cls: 0 };
      try { new PerformanceObserver(l => { const e = l.getEntries(); r.lcp = Math.round(e[e.length - 1].startTime); }).observe({ type: 'largest-contentful-paint', buffered: true }); } catch {}
      try { new PerformanceObserver(l => { for (const e of l.getEntries()) if (!e.hadRecentInput) r.cls += e.value; }).observe({ type: 'layout-shift', buffered: true }); } catch {}
      setTimeout(() => { r.cls = +r.cls.toFixed(3); ok(r); }, 300);
    })`);
    const m = Object.fromEntries((((await p.cdp('Performance.getMetrics')).result || {}).metrics || []).map(x => [x.name, x.value]));
    console.log(`속도: DOMContentLoaded ${v.dcl}ms · load ${v.load}ms · LCP ${v.lcp ?? '?'}ms · CLS ${v.cls} · DOM ${m.Nodes ?? '?'}개 · JS 메모리 ${Math.round((m.JSHeapUsedSize || 0) / 1048576)}MB · 레이아웃 ${m.LayoutCount ?? '?'}번 · 스크립트 ${Math.round((m.ScriptDuration || 0) * 1000)}ms`);
  }
  if (opt.png) {
    const f = resolve(home(String(opt.png)));
    if (!/\.png$/i.test(f)) say(2, '--png 는 .png 파일 이름이어야 해요');
    mkdirSync(dirname(f), { recursive: true });
    writeFileSync(f, await p.png());
    console.log('사진: ' + f);
  }
  if (EVERY) await fit(p);
  let errs = [...new Set(consoleErr.filter(Boolean))];
  if (errs.some(e => e.startsWith('네트워크'))) errs = errs.filter(e => !e.startsWith('Failed to load resource'));   // 같은 실패를 크롬이 한 번 더 적은 줄
  console.log(errs.length ? '오류 ' + errs.length + '개:\n' + errs.slice(0, 15).map(e => '- ' + cut(e, 300)).join('\n') + (errs.length > 15 ? '\n- …' : '') : '오류 없음');
  p.close();
}

// =================================================================== 폭마다 재기 (12-25)
// 어떤 폭에서만 깨지는 화면은 사진 몇 장으로 찾지 못하고, 폭마다 브라우저를 다시 열면 몇 분이 간다. 한 번 열어 창 폭만 바꿔 가며 잰다.
async function fit(p) {
  const widths = Array.from({ length: 57 }, (_, i) => 320 + i * 20), found = new Map();
  await p.js(`document.head.insertAdjacentHTML('beforeend', '<style id="plop-fit">*,*::before,*::after{transition:none!important;animation:none!important}</style>')`);
  for (const w of widths) {
    await p.size(w);
    for (const [key, text] of await p.js(`(${crowded})()`) || []) {
      if (!found.has(key)) found.set(key, { text, at: [] });
      found.get(key).at.push(w);
    }
  }
  await p.js(`document.getElementById('plop-fit').remove()`);
  await p.size(p.w);
  const spans = at => at.filter(w => !at.includes(w - 20)).map(from => {
    let to = from;
    while (at.includes(to + 20)) to += 20;
    return from === to ? from : from + '~' + to;
  }).join(', ');
  const rows = [...found.values()].sort((a, b) => b.at.length - a.at.length).map(f => `- ${f.at.length === widths.length ? '모든 폭' : '폭 ' + spans(f.at)}: ${f.text}`);
  console.log(rows.length ? `폭 320~1440 에서 살펴볼 곳 ${rows.length}개. 일부러 그런 것인지 그 폭을 --w 로 열어 사진으로 보세요:\n${rows.slice(0, 8).join('\n')}`
    : '폭 320~1440 어디서도 겹치거나 넘치거나 잘린 곳 없음');
}

// 화면 안에서 돈다. 지금 폭에서 겹치고 넘치고 잘린 곳을 [같은 것끼리 묶는 이름, 보일 말] 로 돌려준다. 3픽셀까지는 넘어간다.
function crowded() {
  const page = document.documentElement, W = page.clientWidth, all = [...document.body.querySelectorAll('*')], css = e => getComputedStyle(e);
  const found = new Map(), boxes = [], rooms = new Map();
  const kind = e => e.tagName.toLowerCase() + (e.classList[0] ? '.' + e.classList[0] : '');
  const name = e => { const t = (e.innerText || '').trim().replace(/\s+/g, ' '); return (t ? `「${t.slice(0, 16)}」 ` : '') + kind(e); };
  const note = (what, text, ...who) => { const key = [what, ...who.map(kind)].join(' '); if (!found.has(key)) found.set(key, text); };
  const meet = (a, b) => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) });
  const depth = r => Math.min(r.right - r.left, r.bottom - r.top);
  const room = e => {      // 이 요소 안에 든 것이 보이는 칸, 흐린 정도, 옆으로 밀어 볼 수 있는지
    if (!e) return { clip: { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 }, clear: 1, slides: false };
    if (!rooms.has(e)) {
      const up = room(e.parentElement), c = css(e);
      rooms.set(e, { clip: c.overflow === 'visible' ? up.clip : meet(up.clip, e.getBoundingClientRect()), clear: up.clear * c.opacity, slides: up.slides || /auto|scroll/.test(c.overflowX) });
    }
    return rooms.get(e);
  };
  const wider = page.scrollWidth - W, past = e => e.getBoundingClientRect().right > W + 3;
  if (wider > 3) {
    const who = all.find(e => past(e) && css(e).position !== 'fixed' && ![...e.children].some(past)) || document.body;
    note('넘침', `화면이 옆으로 ${wider}px 넘침, ${name(who)}`, who);
  }
  for (const e of all) {
    const c = css(e), box = e.getBoundingClientRect(), up = room(e.parentElement);
    if (depth(box) < 3 || c.visibility !== 'visible' || c.display === 'inline' || up.clear * c.opacity < .1 || (e.closest('svg') || e) !== e) continue;
    const words = [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim()), part = /^(IMG|INPUT|SELECT|TEXTAREA|BUTTON|CANVAS|VIDEO|svg)$/.test(e.tagName);
    const drawn = parseFloat(c.borderTopWidth) > 0 || !/^transparent$|, 0\)$/.test(c.backgroundColor);
    if (!words && !part && !drawn) continue;
    let seen = box, right = box.right;
    if (words) {
      const range = document.createRange();
      range.selectNodeContents(e);
      const text = range.getBoundingClientRect(), x = Math.max(text.right - box.right, box.left - text.left);
      const y = Math.max(text.bottom - box.bottom, box.top - text.top) - parseFloat(c.fontSize) * .35;      // 글자의 네모는 줄 높이보다 조금 크다
      const rule = x > 3 ? c.overflowX : y > 3 ? c.overflowY : '';
      if (rule === 'visible' && drawn) note('나옴', `${name(e)} 글이 칸 밖으로 ${Math.round(Math.max(x, y))}px 나옴`, e);
      if (/hidden|clip/.test(rule) && c.textOverflow !== 'ellipsis' && c.webkitLineClamp === 'none') note('잘림', `${name(e)} 글이 잘림`, e);
      if (c.overflowX === 'visible') right = drawn ? Math.max(right, text.right) : text.right;
      if (!drawn) seen = text;
    }
    if ((words || part) && wider <= 3 && !up.slides && right > W + 3 && box.left < W - 3) note('가림', `${name(e)} 오른쪽이 화면 밖으로 ${Math.round(right - W)}px 나가 안 보임`, e);
    seen = meet(seen, up.clip);
    if (depth(seen) > 3 && boxes.length < 500) boxes.push([e, seen]);
  }
  const lifted = (a, b) => { for (; !a.contains(b); a = a.parentElement) if (!/static|relative/.test(css(a).position)) return true; return false; };      // 일부러 띄운 것은 겹쳐도 된다
  for (let i = 0; i < boxes.length; i++) for (let k = i + 1; k < boxes.length; k++) {
    const [a, p] = boxes[i], [b, q] = boxes[k], over = depth(meet(p, q));
    if (over > 3 && !a.contains(b) && !b.contains(a) && !lifted(a, b) && !lifted(b, a)) note('겹침', `${name(a)}, ${name(b)} ${Math.round(over)}px 겹침`, a, b);
  }
  return [...found];
}

// =================================================================== 크롬(웹)
// An isolated workbench for before/after captures. Serve only local assets
// and synthetic responses in this tab. No listener or live plop API needed.
async function sampleWorkbench(cdp, file) {
  const origin = 'https://plop.test', project = '여름 음악회';
  const items = ['me', 'run', 'new', 'later', 'done'].map((phase, i) => ({
    id: i + 1, job: 101 + i, project, phase, updated: Date.now() / 1000 - i * 60,
    title: ['신청 페이지', '초청 명단', '공연 포스터', '리허설 일정', '안내 문구'][i],
    sub: ['게시 전 확인', '중복 확인 중', '시안 2개', '일정 확정 대기', '수정 완료'][i],
    engine: ['codex', 'claude', 'gemini', 'codex', 'claude'][i]
  }));
  const responses = new Map([
    ['/desktop', {version: 1, assignmentLimit: 12, workfolders: 1, permission: {level: 'super'}, projects: [{name: project}], items}],
    ['/workbench', {version: 1, items}], ['/threads', {threads: items}],
    ['/projects/cards', {projects: [{name: project, state: 'on', threads: items}]}],
    ['/state', {jobs: [], asks: [], worker: 'idle', done: [], mine: [], today: [], talk: [], agents: [], msgs: [], engines: []}],
    ['/inbox', {me: [items[0]], new: [items[2]], count: 1}],
    ['/project/' + encodeURIComponent(project) + '/room', {name: project, items: [
      {k: 'me', text: '신청 페이지와 초청 명단을 확인해 줘.', entry: 7},
      {k: 'sent', entry: 7, lines: items.slice(0, 2)}
    ]}]
  ]);
  for (const row of items) {
    responses.set('/threads/' + row.id, {...row, items: [{kind: 'talk', who: 'plop', text: row.sub, done: true}]});
    responses.set('/jobs/' + row.job, {job: {id: row.job, status: row.phase === 'run' ? 'running' : 'done',
      title: row.title, result_text: row.id === 1 ? '여름 음악회\n\n7월 17일 저녁 7시\n한빛관 2층 공연장\n\n관람 신청은 7월 10일까지 받습니다.' : row.sub}});
    responses.set('/jobs/' + row.job + '/diff', {files: [], sites: []});
  }
  const files = new Map([['/', ['text/html; charset=utf-8', readFileSync(file)]]]);
  for (const [path, type] of [['/i18n.js', 'text/javascript'], ['/fonts/pretendard-variable.woff2', 'font/woff2']]) {
    const asset = join(dirname(file), path);
    if (existsSync(asset) && !lstatSync(asset).isSymbolicLink()) files.set(path, [type, readFileSync(asset)]);
  }
  function respond({requestId, request}) {
    const url = new URL(request.url);
    if (url.origin === 'https://fonts.googleapis.com' && url.pathname === '/css2')
      return void cdp('Fetch.fulfillRequest', {requestId, responseCode: 204});
    if (url.origin !== origin) return void cdp('Fetch.failRequest', {requestId, errorReason: 'BlockedByClient'});
    const [type, body] = files.get(url.pathname) ||
      ['application/json', Buffer.from(JSON.stringify(responses.get(url.pathname) || {ok: true}))];
    void cdp('Fetch.fulfillRequest', {requestId, responseCode: 200, body: body.toString('base64'),
      responseHeaders: [{name: 'Content-Type', value: type}, {name: 'Content-Security-Policy',
        value: "connect-src 'self'; form-action 'none'; frame-src 'none'; worker-src 'none'; object-src 'none'"}]});
  }
  const intercept = await cdp('Fetch.enable', {patterns: [{urlPattern: '*'}]});
  if (intercept.error) say(3, '예시 화면을 준비하지 못했어요.');
  await cdp('Page.addScriptToEvaluateOnNewDocument', {source:
    'window.PLOP_API=""; window.EventSource=class extends EventTarget { close(){} };'});
  return {url: origin + '/', respond};
}

async function openWeb() {
  const chrome = process.env.APPSHOT_CHROME || ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Chromium.app/Contents/MacOS/Chromium',
    '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge', '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser'].find(existsSync);
  if (!chrome) say(3, '크롬 계열 브라우저가 없어 웹 화면을 찍지 못해요.');
  if (process.env.SANDBOX_RUNTIME && !process.env.PLOP_CAGE)   // Claude Code 샌드박스 안: 기다려도 열리지 않는다
    say(3, '샌드박스 안이라 브라우저를 열 수 없어요. 이 명령 하나만 따로 실행하면 밖에서 돌아요(반복문·파이프·&&·; 로 잇지 않기). 여러 폭은 반복하지 말고 `보기` 를 --w 없이 한 번 부르면 모두 재 드려요.');
  const toUrl = u => {
    if (/^https?:\/\//.test(u)) return u;
    const [f, ...hash] = home(u).split('#');
    if (basename(f) === 'index.html' && existsSync(join(dirname(resolve(f)), 'page.html'))) try {   // plop 화면은 조각에서 새로 짓고 연다
      execFileSync('python3', [fileURLToPath(new URL('../page.py', import.meta.url)), dirname(resolve(f))]);
    } catch {}
    if (!existsSync(resolve(f))) say(2, '파일이 없어요: ' + resolve(f));
    return pathToFileURL(resolve(f)).href + (hash.length ? '#' + hash.join('#') : '');
  };
  const sample = opt.fixture === 'workbench';
  if (opt.fixture !== undefined && (!sample || !/(^|\/)web\/index\.html$/.test(what) || /^\w+:/.test(what)))
    say(2, '--fixture workbench는 로컬 web/index.html을 지정하세요.');
  toUrl(what);   // 파일이 없으면 여기서 멈춤
  const plopProf = join(plopData, 'browser', 'profile');   // shot-1211(548) 비어 있으면 plop 전용 브라우저 자리(로그인 그대로)
  let busy = false; try { lstatSync(join(plopProf, 'SingletonLock')); busy = true; } catch {}
  const prof = (!sample && !process.env.APPSHOT_FRESH && existsSync(plopProf) && !busy) ? plopProf : join(tmp, 'prof');
  try { rmSync(join(prof, 'DevToolsActivePort'), { force: true }); } catch {}
  const ch = spawn(chrome, ['--headless=new', '--use-mock-keychain', '--remote-debugging-port=0', '--user-data-dir=' + prof, '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-background-networking', '--mute-audio', '--hide-scrollbars', '--force-device-scale-factor=' + num('dpr', 2, 1, 4),
    ...(process.env.PLOP_CAGE ? ['--no-sandbox'] : []), 'about:blank'], { stdio: 'ignore' });
  let gone = false; ch.once('exit', () => { gone = true; });
  process.prependListener('exit', () => { try { ch.kill('SIGKILL'); } catch {} });
  setTimeout(() => say(3, '웹 화면 찍기가 너무 오래 걸려 멈췄어요.'), 150000 + num('wait', 1500) + num('secs', 6, 1, 20) * 1000).unref();
  const portFile = join(prof, 'DevToolsActivePort');   // shot-1211
  let t;
  for (let i = 0; i < 80 && !t && !gone; i++) {
    await sleep(250);
    try { t = (await (await fetch('http://127.0.0.1:' + readFileSync(portFile, 'utf8').split('\n')[0] + '/json/list')).json()).find(x => x.type === 'page'); } catch {}
  }
  if (!t) say(3, '브라우저를 열지 못했어요.');
  const s = new WebSocket(t.webSocketDebuggerUrl), wait = new Map(); let id = 0, loaded = () => {}, frameFn = null;
  await new Promise((ok, no) => { s.onopen = ok; s.onerror = no; });
  s.onclose = () => say(3, '브라우저가 도중에 꺼졌어요. 샌드박스 안이면 이 명령 하나만 따로 실행하세요.');
  const cdp = (method, params = {}) => new Promise(ok => { wait.set(++id, ok); s.send(JSON.stringify({ id, method, params })); });
  let fixture;
  s.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.method === 'Fetch.requestPaused' && fixture) return fixture.respond(m.params);
    if (m.method === 'Page.loadEventFired') loaded();
    if (m.method === 'Runtime.exceptionThrown') { const x = m.params.exceptionDetails || {}; consoleErr.push(String((x.exception || {}).description || x.text || '').split('\n')[0].slice(0, 300)); }   // shot-1211(552)
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') consoleErr.push((m.params.args || []).map(v => v.value ?? v.description ?? '').join(' ').slice(0, 300));
    if (m.method === 'Log.entryAdded' && m.params.entry && m.params.entry.level === 'error') consoleErr.push(String(m.params.entry.text || '').slice(0, 300));
    if (m.method === 'Network.requestWillBeSent' && reqUrl.size < 5000) reqUrl.set(m.params.requestId, String((m.params.request || {}).url || ''));   // b6-1211(1008)
    if (m.method === 'Network.responseReceived' && (m.params.response || {}).status >= 400) consoleErr.push('네트워크 ' + m.params.response.status + ' ' + String(m.params.response.url || '').slice(0, 200));
    if (m.method === 'Network.loadingFailed' && !m.params.canceled) consoleErr.push('네트워크 실패 ' + (m.params.errorText || '') + ' ' + (reqUrl.get(m.params.requestId) || '').slice(0, 200));
    if (m.method === 'Page.screencastFrame') { if (frameFn) frameFn(m.params.data, m.params.metadata.timestamp); cdp('Page.screencastFrameAck', { sessionId: m.params.sessionId }); }
    if (wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); }
  };
  const w = num('w', 430, 100, 4000), h = num('h', 932, 100, 4000), dpr = num('dpr', 2, 1, 4);
  webBox = { w, h };
  await cdp('Page.enable');
  await cdp('Runtime.enable'); await cdp('Log.enable'); await cdp('Network.enable');   // shot-1211(552)
  if (opt.perf) await cdp('Performance.enable');   // cli-1217 보기 --perf: 열기 전부터 세야 레이아웃·스크립트 시간이 잡힌다
  const size = width => cdp('Emulation.setDeviceMetricsOverride', { width, height: h, deviceScaleFactor: dpr, mobile: width < 600 });
  await size(w);
  if (opt.theme) await cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: opt.theme === 'dark' ? 'dark' : 'light' }] });   // newapp-1217
  const js = async code => {
    const r = await cdp('Runtime.evaluate', { expression: code, awaitPromise: true, returnByValue: true });
    if (r.result && r.result.exceptionDetails) say(3, 'js 가 실패했어요: ' + String((r.result.exceptionDetails.exception || {}).description || r.result.exceptionDetails.text).slice(0, 300));
    return r.result && r.result.result ? r.result.result.value : undefined;
  };
  if (sample) fixture = await sampleWorkbench(cdp, resolve(home(what)));
  const nav = async u => {
    const load = new Promise(ok => { loaded = ok; });
    const r = await cdp('Page.navigate', { url: fixture?.url || toUrl(u) });
    if (r.error || (r.result && r.result.errorText)) say(3, '화면을 열지 못했어요: ' + (r.error ? r.error.message : r.result.errorText));
    await Promise.race([load, sleep(20000)]);
  };
  await nav(what);
  if (jobNo && !process.env.PLOP_SHOTS) {   // shot-1211(552) 찍는 동안 2초마다 마지막 화면 → GET /jobs/<일>/live.jpg
    const liveDir = join(shots, 'live'), liveF = join(liveDir, jobNo + '.jpg');
    try { mkdirSync(liveDir, { recursive: true }); } catch {}
    const tick = async () => { try { const p = await cdp('Page.captureScreenshot', { format: 'jpeg', quality: 55 }); if (p.result && p.result.data) { writeFileSync(liveF + '.tmp', Buffer.from(p.result.data, 'base64')); renameSync(liveF + '.tmp', liveF); } } catch {} };
    tick(); setInterval(tick, 2000).unref();
  }
  const mouse = async (x, y) => {
    await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await sleep(60);
    await cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  };
  const KEYS = { Enter: ['\r', 13], Tab: ['\t', 9], Escape: ['', 27], Backspace: ['', 8], ArrowDown: ['', 40], ArrowUp: ['', 38], ArrowLeft: ['', 37], ArrowRight: ['', 39] };
  return {
    w, h, dpr, cdp, js, nav, size,
    settle: async () => { await sleep(num('wait', 1500)); if (opt.js) { await js(opt.js); await sleep(num('wait', 1500)); } },
    png: async () => { const p = await cdp('Page.captureScreenshot', { format: 'png' }); if (!p.result || !p.result.data) say(3, '화면을 찍지 못했어요.'); return Buffer.from(p.result.data, 'base64'); },
    onFrame: fn => { frameFn = fn; },
    click: async a => {
      let pt = xy(a);
      if (!pt) {
        pt = await js(`(()=>{const e=document.querySelector(${JSON.stringify(a)});if(!e)return null;e.scrollIntoView({block:'center'});const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
        if (!pt) { console.log('알림: 「' + a + '」 를 화면에서 찾지 못했어요.'); return null; }
      }
      await mouse(pt[0], pt[1]);
      return pt;
    },
    key: async k => { const [text, code] = KEYS[k] || [k.length === 1 ? k : '', 0]; await cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: k, text, windowsVirtualKeyCode: code }); await cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: k, windowsVirtualKeyCode: code }); },
    close: () => { s.onclose = null; try { s.close(); } catch {} try { ch.kill('SIGKILL'); } catch {} },
  };
}

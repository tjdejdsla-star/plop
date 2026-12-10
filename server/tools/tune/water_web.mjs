// plop 저절로 다듬기 - 웹 물방울 끊김 재기 (2026-12-03)
// 쓰는 법: node water_web.mjs <index.html 이 있는 폴더> [초=6]
// 머리 없는 Chrome 으로 index.html 을 예시 모드로 열고, 물방울이 움직이는 동안 화면 한 장 사이 간격을 잰다.
// 마지막 줄에 점수(장면 하나에 든 주 스레드 일 ms, 낮을수록 좋음. TUNE_SCORE=slow 면 느린 장면 비율 %)를 낸다. 진짜 plop 서버에는 아무것도 보내지 않는다(file:// 로 열고 바깥 요청은 막음).
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const dir = resolve(process.argv[2] || '.');
const secs = Number(process.argv[3] || 6);
const page = join(dir, 'index.html');
if (!existsSync(page)) { console.error('index.html 이 없어요: ' + page); process.exit(2); }
const CHROME = process.env.TUNE_CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const prof = mkdtempSync(join(tmpdir(), 'plop-tune-'));
const port = 9400 + Math.floor(Math.random() * 400);
const ch = spawn(CHROME, ['--headless=new', '--remote-debugging-port=' + port, '--user-data-dir=' + prof,
  '--window-size=430,932', '--force-device-scale-factor=2', '--no-first-run', '--no-default-browser-check',
  '--disable-extensions', '--disable-background-networking', '--mute-audio', '--js-flags=--max-old-space-size=256',
  'about:blank'], { stdio: 'ignore' });
const done = (code, msg) => { try { ch.kill('SIGKILL'); } catch {} try { rmSync(prof, { recursive: true, force: true }); } catch {} if (msg) console.log(msg); process.exit(code); };
setTimeout(() => done(3, '시간이 넘었어요'), (secs + 40) * 1000);
const sleep = ms => new Promise(r => setTimeout(r, ms));

let ws = null;
for (let i = 0; i < 60 && !ws; i++) {
  await sleep(250);
  try {
    const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const t = list.find(x => x.type === 'page');
    if (t) ws = t.webSocketDebuggerUrl;
  } catch {}
}
if (!ws) done(3, 'Chrome 을 열지 못했어요');
const sock = new WebSocket(ws);
await new Promise((ok, no) => { sock.onopen = ok; sock.onerror = no; });
let nid = 0; const wait = new Map();
sock.onmessage = e => { const m = JSON.parse(e.data); if (m.id && wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } };
const cdp = (method, params = {}) => new Promise(ok => { const id = ++nid; wait.set(id, ok); sock.send(JSON.stringify({ id, method, params })); });
const ev = async expr => { const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); return r.result && r.result.result ? r.result.result.value : undefined; };

await cdp('Network.enable');
await cdp('Network.setBlockedURLs', { urls: ['http://*', 'https://*', 'ws://*', 'wss://*'] });   // 바깥·plop 서버로 아무것도 안 감
await cdp('Page.enable');
await cdp('Page.navigate', { url: 'file://' + page + '#demo' });
for (let i = 0; i < 40; i++) { await sleep(250); if (await ev('!!(window.__hub && window.__hub.demo)')) break; }
if (!(await ev('!!(window.__hub && window.__hub.demo)'))) done(4, '화면이 준비되지 않았어요');
const RATE = Number(process.env.TUNE_CPU || 4);   // 아이폰처럼 느린 CPU 흉내(4배 느리게): 끊김이 드러나고 숫자가 덜 흔들림
await cdp('Emulation.setCPUThrottlingRate', { rate: RATE });
await cdp('Performance.enable');
await sleep(800);
const metric = async () => { const r = await cdp('Performance.getMetrics'); const m = {}; for (const x of (r.result && r.result.metrics) || []) m[x.name] = x.value; return m; };
const m0 = await metric();
const out = await ev(`new Promise(ok => {
  const H = window.__hub; let fr = [], last = performance.now(), t0 = last, i = 0;
  try { H.demo(); } catch (e) {}
  const kick = setInterval(() => { try { H.demo(); } catch (e) {} }, 2500);
  requestAnimationFrame(function f() { const now = performance.now(); fr.push(now - last); last = now;
    if (now - t0 < ${secs * 1000}) requestAnimationFrame(f); else { clearInterval(kick); ok(fr.slice(3)); } });
})`);
if (!Array.isArray(out) || out.length < 30) done(5, '장면을 충분히 못 쟀어요');
const m1 = await metric();
const busy = ((m1.TaskDuration || 0) - (m0.TaskDuration || 0)) * 1000 / out.length;   // 장면 하나에 든 주 스레드 일(ms)
const s = out.slice().sort((a, b) => a - b);
const p = q => s[Math.min(s.length - 1, Math.floor(q * s.length))];
const slow = out.filter(x => x > 20).length / out.length * 100;
console.log(JSON.stringify({ frames: out.length, p50: +p(0.5).toFixed(2), p95: +p(0.95).toFixed(2), worst: +s[s.length - 1].toFixed(1), slow_pct: +slow.toFixed(2), busy_ms: +busy.toFixed(3), cpu: RATE }));
done(0, 'score: ' + (process.env.TUNE_SCORE === 'slow' ? slow.toFixed(2) : busy.toFixed(3)));

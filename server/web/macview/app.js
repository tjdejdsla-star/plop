// plop Mac 화면 보기: 폰 연결(QR) 위로 Mac 을 보고 조종하는 화면. 바이트는 macview.py 가 옮깁니다.
// 화면을 받아 그리는 일은 공개 뷰어 noVNC 가 하고, 여기서는 보는 범위(확대·이동)와
// 손가락 동작, 키보드, 연결 상태만 다룹니다.
//
// 손가락 동작
//   터치패드: 밀면 커서 이동 · 톡 = 누르기 · 두 손가락 톡 = 오른쪽 누르기
//             길게 누른 채 움직이면 끌기 · 두 손가락 밀기 = 스크롤 · 두 손가락 벌리기 = 확대
//   바로 누르기: 톡 한 자리를 누름 · 한 손가락 밀기 = 화면 옮기기 · 나머지는 같음
import { RFB } from './novnc.js';
import { desktop, keyboard } from './keys.js';

const $ = (id) => document.getElementById(id);
const body = document.body;
const el = {
  stage: $('stage'), view: $('view'), screen: $('screen'), cursor: $('cursor'), pad: $('pad'), hint: $('hint'),
  gateTitle: $('gateTitle'), gateText: $('gateText'), login: $('login'), userRow: $('userRow'),
  user: $('user'), pass: $('pass'), passLabel: $('passLabel'), retry: $('retry'),
  bar: $('bar'), modePad: $('modePad'), modeDirect: $('modeDirect'), btnView: $('btnView'), viewName: $('viewName'),
  btnKbd: $('btnKbd'), btnKeys: $('btnKeys'), keys: $('keys'), btnQuit: $('btnQuit'), kbd: $('kbd'),
};

// 폰 연결은 HTTP 요청만 나르므로, 받기는 끝나지 않는 GET 하나, 보내기는 번호를 매긴 POST 로 하고
// 화면 그리는 쪽(noVNC)에는 WebSocket 처럼 보이게 합니다.
const REFUSED = {
  'sharing-off': ['Mac 의 화면 공유가 꺼져 있어요', 'Mac 에서 시스템 설정 > 일반 > 공유를 열고 ‘화면 공유’를 켜 주세요. 한 번만 켜 두면 돼요.'],
  busy: ['이미 다른 기기에서 보고 있어요', '다른 기기에서 화면을 닫고 다시 연결해 주세요.'],
  'not-allowed': ['이 기기는 Mac 화면 보기가 꺼져 있어요', 'Mac 의 plop 에서 설정 > Mac > 기기를 열고 이 기기의 화면 보기를 켜 주세요.'],
  'need-tailscale': ['밖에서는 Tailscale 로 볼 수 있어요', '두 기기에서 Tailscale 을 켜고 plop 앱에서 열어 주세요. 브라우저로 연 plop 에서는 볼 수 없어요.'],
  stopped: ['Mac 에서 화면 보기를 끊었어요', '계속 보려면 잠시 뒤에 다시 연결해 주세요.'],
  'too-many': ['잠깐 쉬었다 다시 해 주세요', '짧은 동안 너무 여러 번 연결했어요. 1분 뒤에 다시 연결해 주세요.'],
};
const b64 = (u8) => { let t = ''; for (let i = 0; i < u8.length; i += 0x8000) t += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(t); };
const post = (path, d, more) => fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(d), cache: 'no-store', ...more });
function linkChannel() {
  const ch = { binaryType: 'arraybuffer', protocol: '', readyState: 0, onopen: null, onmessage: null, onclose: null, onerror: null };
  let sid = '', n = 0, out = [], flying = 0, timer = 0;
  const stop = new AbortController();
  const bye = () => { if (sid) post('close', { sid }, { keepalive: true }).catch(() => {}); };
  const end = (code) => {
    if (ch.readyState === 3) return;
    ch.readyState = 3; stop.abort(); window.removeEventListener('pagehide', bye);
    if (ch.onclose) ch.onclose({ code, reason: '', wasClean: code === 1000 });
  };
  function flush() {                        // 잇달아 온 것은 한 번에 묶고, 답을 기다리는 것이 넷이면 쉬었다 묶어 보냄
    clearTimeout(timer); timer = 0;
    if (!out.length || flying >= 4 || ch.readyState !== 1) return;
    const all = new Uint8Array(out.reduce((k, p) => k + p.length, 0));
    let at = 0; for (const p of out) { all.set(p, at); at += p.length; }
    out = []; flying++;
    post('send', { sid, n: n++, d: b64(all) }).then((r) => { if (!r.ok) throw new Error('send'); flying--; flush(); }).catch(() => end(1006));
  }
  ch.send = (data) => {
    out.push(data instanceof ArrayBuffer ? new Uint8Array(data.slice(0)) : new Uint8Array(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength)));
    if (!timer) timer = setTimeout(flush, 8);
  };
  ch.close = () => { if (ch.readyState === 3) return; bye(); end(1000); };
  window.addEventListener('pagehide', bye);
  (async () => {
    try {
      const j = await (await post('open', {})).json();
      if (!j.ok) { st.refused = REFUSED[j.code || j.error] || ''; return end(1006); }
      sid = j.sid;
      if (ch.readyState === 3) return bye();
      const r = await fetch('stream?sid=' + sid, { cache: 'no-store', signal: stop.signal });
      if (!r.ok) return end(1006);
      ch.readyState = 1;
      if (ch.onopen) ch.onopen({});
      const rd = r.body.getReader();
      let head = new Uint8Array(4), hn = 0, buf = null, bn = 0;       // [길이 4바이트][내용] 을 풀어 덩이마다 건넴
      for (;;) {
        const { done, value } = await rd.read();
        if (done) break;
        for (let i = 0; i < value.length;) {
          if (!buf) {
            head[hn++] = value[i++];
            if (hn < 4) continue;
            hn = 0; bn = 0;
            const len = new DataView(head.buffer).getUint32(0);
            if (len) buf = new Uint8Array(len);
            continue;
          }
          const k = Math.min(buf.length - bn, value.length - i);
          buf.set(value.subarray(i, i + k), bn); bn += k; i += k;
          if (bn === buf.length) { const b = buf.buffer; buf = null; if (ch.onmessage && ch.readyState === 1) ch.onmessage({ data: b }); }
        }
      }
      end(1000);
    } catch (e) { end(1006); }
  })();
  return ch;
}
// 암호는 이 화면을 연 plop 화면이 떠 있는 동안 메모리에만 둡니다(저장하지 않음).
const home = (() => { try { return window.parent.document ? window.parent : window; } catch (e) { return window; } })();
const keep = (c) => { home.__macview = c; };
const kept = () => home.__macview || null;

const KEY = {
  Escape: 0xff1b, Tab: 0xff09, Return: 0xff0d, BackSpace: 0xff08, space: 0x20,
  Left: 0xff51, Up: 0xff52, Right: 0xff53, Down: 0xff54,
  shift: 0xffe1, ctrl: 0xffe3, alt: 0xffe9, meta: 0xffe7, super: 0xffeb,
};
const modSym = { cmd: KEY.super, opt: KEY.alt, ctrl: KEY.ctrl, shift: KEY.shift };   // ⌘ 와 ⌥ 의 번호는 상대가 알려 준다(status 의 keys)

const TAP_MS = 350, HOLD_MS = 420, SLOP = 8, WHEEL_STEP = 22, MAX_ZOOM = 4;
const WHEEL = { up: 8, down: 16, left: 32, right: 64 };

const st = {
  rfb: null, connected: false, wantOpen: true, authFailed: false, retries: 0,
  creds: null,                       // 이 탭이 열려 있는 동안만 기억(저장하지 않음)
  fbW: 0, fbH: 0, s: 1, tx: 0, ty: 0,
  cur: { x: 0, y: 0 }, mask: 0, mode: 'pad', viewIdx: 0, views: [],
  mods: new Set(), kv: '', kbdOpen: false, lastTap: null, helped: false,
  needUser: false, refused: '',
};
try { const m = localStorage.getItem('plop.screen.mode'); if (m === 'pad' || m === 'direct') st.mode = m; } catch (e) { /* 저장소 없음 */ }

const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

// ---------- 알림 한 줄 ----------
let hintTimer = 0;
function hint(text, ms = 2600) {
  el.hint.textContent = text;
  el.hint.classList.add('show');
  clearTimeout(hintTimer);
  hintTimer = setTimeout(() => el.hint.classList.remove('show'), ms);
}

// ---------- 보는 범위 ----------
function area() {
  const vv = window.visualViewport;
  const w = vv ? vv.width : window.innerWidth;
  const h = vv ? vv.height : window.innerHeight;
  let reserve = 0;
  if (st.connected) {
    const br = el.bar.getBoundingClientRect();
    reserve = Math.max(0, h - br.top + 6);
    if (!el.keys.hidden) reserve = Math.max(reserve, h - el.keys.getBoundingClientRect().top + 6);
  }
  return { w, h: Math.max(80, h - reserve) };
}
function minScale() { const a = area(); return Math.min(a.w / st.fbW, a.h / st.fbH); }
function clampView() {
  const a = area(), cw = st.fbW * st.s, ch = st.fbH * st.s;
  st.tx = cw <= a.w ? (a.w - cw) / 2 : clamp(st.tx, a.w - cw, 0);
  st.ty = ch <= a.h ? (a.h - ch) / 2 : clamp(st.ty, a.h - ch, 0);
}
function applyView() {
  el.view.style.transform = `translate(${st.tx}px,${st.ty}px) scale(${st.s})`;
  el.cursor.style.transform = `translate(${st.cur.x}px,${st.cur.y}px) scale(${1 / st.s})`;
  el.viewName.textContent = st.viewIdx < 0 ? '확대' : st.views[st.viewIdx].name;
}
function buildViews() {
  const all = { name: '전체', x: 0, y: 0, w: st.fbW, h: st.fbH };
  const r = st.fbW / st.fbH;
  let cols = 1, rows = 1;
  if (r > 2.6) cols = Math.round(r / 1.78);            // 모니터가 옆으로 나란히
  else if (r < 1.1) rows = Math.max(1, Math.round(1.78 / r)); // 위아래로
  const list = [all];
  if (cols * rows > 1) {
    const w = st.fbW / cols, h = st.fbH / rows;
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) list.push({ name: String(list.length), x: i * w, y: j * h, w, h });
  }
  st.views = list;
}
function showView(idx) {
  st.viewIdx = idx;
  const v = st.views[idx], a = area();
  st.s = clamp(Math.min(a.w / v.w, a.h / v.h), minScale(), MAX_ZOOM);
  st.tx = (a.w - v.w * st.s) / 2 - v.x * st.s;
  st.ty = (a.h - v.h * st.s) / 2 - v.y * st.s;
  clampView(); applyView();
}
function nextView() {
  if (st.views.length > 1) { showView(st.viewIdx < 0 ? 0 : (st.viewIdx + 1) % st.views.length); return; }
  if (st.viewIdx === 0) zoomAt(st.cur.x, st.cur.y, minScale() * 2.5); else showView(0);
}
function zoomAt(fx, fy, s) {            // 화면 속 한 점을 가운데에 두고 확대
  const a = area();
  st.viewIdx = -1; st.s = clamp(s, minScale(), MAX_ZOOM);
  st.tx = a.w / 2 - fx * st.s; st.ty = a.h / 2 - fy * st.s;
  clampView(); applyView();
}
function toFb(cx, cy) { return { x: (cx - st.tx) / st.s, y: (cy - st.ty) / st.s }; }
function follow() {                     // 커서가 보이는 범위 밖으로 나가지 않게 따라감
  const a = area(), mx = Math.min(64, a.w * 0.16), my = Math.min(64, a.h * 0.16);
  const px = st.cur.x * st.s + st.tx, py = st.cur.y * st.s + st.ty;
  if (px < mx) st.tx += mx - px; else if (px > a.w - mx) st.tx -= px - (a.w - mx);
  if (py < my) st.ty += my - py; else if (py > a.h - my) st.ty -= py - (a.h - my);
  clampView();
}
function relayout() {
  if (!st.connected || !st.fbW) return;
  if (st.viewIdx >= 0) showView(st.viewIdx);
  else { st.s = clamp(st.s, minScale(), MAX_ZOOM); follow(); applyView(); }
}

// ---------- Mac 으로 보내기 ----------
function sendMask(mask) {
  if (!st.connected) return;
  const x = clamp(Math.round(st.cur.x), 0, st.fbW - 1), y = clamp(Math.round(st.cur.y), 0, st.fbH - 1);
  RFB.messages.pointerEvent(st.rfb._sock, x, y, mask);
}
let ptrRaf = 0;
function queuePtr() { if (!ptrRaf) ptrRaf = requestAnimationFrame(() => { ptrRaf = 0; sendMask(st.mask); }); }
function flushPtr() { if (ptrRaf) { cancelAnimationFrame(ptrRaf); ptrRaf = 0; } sendMask(st.mask); }
let upTimer = 0;
function click(bit) {                    // 눌렀다 떼기. 연달아 오면 앞의 것을 먼저 뗌
  settle();
  if (upTimer) { clearTimeout(upTimer); upTimer = 0; sendMask(0); }
  flushPtr();
  sendMask(bit);
  upTimer = setTimeout(() => { upTimer = 0; sendMask(st.mask); }, 40);
}
function wheel(bit, n = 1) { for (let i = 0; i < n; i++) { sendMask(st.mask | bit); sendMask(st.mask); } }
function moveCur(x, y) { st.cur.x = clamp(x, 0, st.fbW - 1); st.cur.y = clamp(y, 0, st.fbH - 1); }

function releaseMods() {
  if (!st.mods.size) return;
  [...st.mods].reverse().forEach((m) => st.rfb && st.rfb.sendKey(modSym[m], null, false));
  st.mods.clear();
  el.keys.querySelectorAll('[data-mod]').forEach((b) => b.setAttribute('aria-pressed', 'false'));
}
function tapKey(sym) {
  if (!st.connected) return;
  st.rfb.sendKey(sym, null, true); st.rfb.sendKey(sym, null, false);
  releaseMods();
}
function typeChar(ch) {
  if (ch === '\n' || ch === '\r') return tapKey(KEY.Return);
  if (ch === '\t') return tapKey(KEY.Tab);
  const cp = ch.codePointAt(0);
  tapKey(cp > 0xff ? 0x01000000 | cp : cp);      // 옛 번호표(keysyms)에는 한글 자모처럼 받는 쪽이 모르는 번호가 있음
}
function combo(text) {                   // 예: "cmd+space"
  if (!st.connected) return;
  const parts = text.split('+'), key = parts.pop();
  releaseMods();
  parts.forEach((m) => st.rfb.sendKey(modSym[m], null, true));
  const sym = KEY[key] !== undefined ? KEY[key] : key.codePointAt(0);
  st.rfb.sendKey(sym, null, true); st.rfb.sendKey(sym, null, false);
  parts.reverse().forEach((m) => st.rfb.sendKey(modSym[m], null, false));
}

// ---------- 손가락 ----------
const touches = new Map();
let g = null;
function setPointerKind(kind) { if (body.dataset.pointer !== kind) { body.dataset.pointer = kind; requestAnimationFrame(relayout); } }
function twoInfo() {
  const [a, b] = [...touches.values()];
  return { d: Math.hypot(a.x - b.x, a.y - b.y), cx: (a.x + b.x) / 2, cy: (a.y + b.y) / 2 };
}
function endDrag() { if (g && g.drag) { st.mask = 0; flushPtr(); g.drag = false; } el.cursor.classList.remove('hold'); }

function touchDown(e) {
  setPointerKind('touch');
  try { el.pad.setPointerCapture(e.pointerId); } catch (err) { /* 이미 끝난 손가락 */ }
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
  const now = performance.now();
  if (touches.size === 1) {
    g = { type: 'one', x0: e.clientX, y0: e.clientY, lx: e.clientX, ly: e.clientY, t0: now, lt: now,
          moved: false, hold: false, drag: false, timer: 0 };
    g.timer = setTimeout(() => {
      if (!g || g.type !== 'one' || g.moved) return;
      g.hold = true;
      if (st.mode === 'direct') { const p = toFb(g.x0, g.y0); moveCur(p.x, p.y); applyView(); flushPtr(); }
      el.cursor.classList.add('hold');
      hint('누른 채 움직이면 끌기, 그대로 떼면 오른쪽 누르기');
    }, HOLD_MS);
  } else if (touches.size === 2) {
    const firstMoved = g && g.type === 'one' && (g.moved || g.hold);
    if (g) { clearTimeout(g.timer); endDrag(); }
    const t = twoInfo();
    g = { type: 'two', t0: now, d0: Math.max(1, t.d), cx0: t.cx, cy0: t.cy, lcx: t.cx, lcy: t.cy, s0: st.s,
          anchor: toFb(t.cx, t.cy), kind: null, moved: firstMoved, accX: 0, accY: 0 };
  } else {
    if (g) { clearTimeout(g.timer); endDrag(); }
    g = { type: 'many' };
  }
}

function touchMove(e) {
  const p = touches.get(e.pointerId);
  if (!p || !g) return;
  p.x = e.clientX; p.y = e.clientY;
  if (g.type === 'one') {
    const now = performance.now(), dt = Math.max(1, now - g.lt);
    const dx = e.clientX - g.lx, dy = e.clientY - g.ly;
    g.lx = e.clientX; g.ly = e.clientY; g.lt = now;
    if (!g.moved) {
      if (Math.hypot(e.clientX - g.x0, e.clientY - g.y0) <= SLOP) return;
      g.moved = true;
      if (g.hold) { settle(); g.drag = true; st.mask = 1; flushPtr(); } else clearTimeout(g.timer);
      return;                           // 처음 튀는 만큼은 버림
    }
    if (st.mode === 'pad') {
      const v = Math.hypot(dx, dy) / dt;                 // 빠르게 밀면 더 멀리
      const gain = 1 + Math.min(1.6, v * 1.1);
      moveCur(st.cur.x + dx * gain / st.s, st.cur.y + dy * gain / st.s);
      follow(); applyView(); queuePtr();
    } else if (g.drag) {
      const q = toFb(e.clientX, e.clientY); moveCur(q.x, q.y); applyView(); queuePtr();
    } else {
      st.viewIdx = st.s > minScale() * 1.001 ? -1 : st.viewIdx;
      st.tx += dx; st.ty += dy; clampView(); applyView();
    }
  } else if (g.type === 'two' && touches.size === 2) {
    const t = twoInfo();
    if (!g.kind) {
      if (Math.abs(t.d / g.d0 - 1) > 0.15 && Math.abs(t.d - g.d0) > 14) g.kind = 'zoom';
      else if (Math.hypot(t.cx - g.cx0, t.cy - g.cy0) > 12) g.kind = 'scroll';
      if (g.kind) {
        g.moved = true;
        if (g.kind === 'scroll' && st.mode === 'direct') { const q = toFb(t.cx, t.cy); moveCur(q.x, q.y); flushPtr(); }
      }
    }
    if (g.kind === 'zoom') {
      st.viewIdx = -1;
      st.s = clamp(g.s0 * t.d / g.d0, minScale(), MAX_ZOOM);
      st.tx = t.cx - g.anchor.x * st.s; st.ty = t.cy - g.anchor.y * st.s;
      clampView(); applyView();
      if (st.s <= minScale() * 1.001) st.viewIdx = 0, applyView();
    } else if (g.kind === 'scroll') {
      g.accX += t.cx - g.lcx; g.accY += t.cy - g.lcy;
      while (g.accY <= -WHEEL_STEP) { wheel(WHEEL.down); g.accY += WHEEL_STEP; }
      while (g.accY >= WHEEL_STEP) { wheel(WHEEL.up); g.accY -= WHEEL_STEP; }
      while (g.accX <= -WHEEL_STEP) { wheel(WHEEL.right); g.accX += WHEEL_STEP; }
      while (g.accX >= WHEEL_STEP) { wheel(WHEEL.left); g.accX -= WHEEL_STEP; }
    }
    g.lcx = t.cx; g.lcy = t.cy;
  }
}

function touchUp(e, cancelled) {
  if (!touches.has(e.pointerId)) return;
  touches.delete(e.pointerId);
  if (!g) return;
  const now = performance.now();
  if (g.type === 'one') {
    clearTimeout(g.timer);
    if (g.drag) endDrag();
    else if (cancelled) { /* 아무것도 안 함 */ }
    else if (g.hold) click(4);
    else if (!g.moved && now - g.t0 < TAP_MS) {
      if (st.mode === 'direct') {
        const near = st.lastTap && now - st.lastTap.t < 420 && Math.hypot(g.x0 - st.lastTap.x, g.y0 - st.lastTap.y) < 26;
        if (!near) { const q = toFb(g.x0, g.y0); moveCur(q.x, q.y); applyView(); }
        st.lastTap = { t: now, x: g.x0, y: g.y0 };
      }
      click(1);
    }
    el.cursor.classList.remove('hold');
    g = null;
  } else if (g.type === 'two') {
    if (!cancelled && !g.moved && now - g.t0 < TAP_MS) {
      if (st.mode === 'direct') { const q = toFb(g.cx0, g.cy0); moveCur(q.x, q.y); applyView(); }
      click(4);
    }
    g = touches.size ? { type: 'done' } : null;
  } else if (!touches.size) g = null;
}

// ---------- 마우스 ----------
const btnMask = (b) => (b & 1 ? 1 : 0) | (b & 2 ? 4 : 0) | (b & 4 ? 2 : 0);
function mouseEvent(e, down) {
  setPointerKind('mouse');
  const q = toFb(e.clientX, e.clientY);
  moveCur(q.x, q.y);
  const mask = btnMask(e.buttons);
  if (mask !== st.mask || down) { st.mask = mask; flushPtr(); } else queuePtr();
  applyView();
}
let wheelAcc = 0, wheelAccX = 0;
function onWheel(e) {
  e.preventDefault();
  if (!st.connected) return;
  const q = toFb(e.clientX, e.clientY);
  if (e.ctrlKey) {                       // 두 손가락 벌리기(트랙패드) 또는 Ctrl+휠: 보는 범위 확대
    const s = clamp(st.s * Math.exp(-e.deltaY * 0.01), minScale(), MAX_ZOOM);
    st.viewIdx = s <= minScale() * 1.001 ? 0 : -1;
    st.s = s; st.tx = e.clientX - q.x * s; st.ty = e.clientY - q.y * s;
    clampView(); applyView();
    return;
  }
  const unit = e.deltaMode === 1 ? 40 : 1;
  wheelAcc += e.deltaY * unit; wheelAccX += e.deltaX * unit;
  moveCur(q.x, q.y);
  let n = Math.min(8, Math.floor(Math.abs(wheelAcc) / 40));
  if (n) { wheel(wheelAcc > 0 ? WHEEL.down : WHEEL.up, n); wheelAcc -= Math.sign(wheelAcc) * n * 40; }
  n = Math.min(8, Math.floor(Math.abs(wheelAccX) / 40));
  if (n) { wheel(wheelAccX > 0 ? WHEEL.right : WHEEL.left, n); wheelAccX -= Math.sign(wheelAccX) * n * 40; }
}

el.pad.addEventListener('pointerdown', (e) => {
  e.preventDefault();
  if (!st.connected) return;
  if (e.pointerType === 'touch') return touchDown(e);
  try { el.pad.setPointerCapture(e.pointerId); } catch (err) { /* 무시 */ }
  if (keys) { settle(); el.kbd.focus({ preventScroll: true }); keys.sync(e, true); }
  else { if (document.activeElement === el.kbd) el.kbd.blur(); st.rfb.focus(); }
  mouseEvent(e, true);
});
el.pad.addEventListener('pointermove', (e) => {
  if (!st.connected) return;
  if (e.pointerType === 'touch') return touchMove(e);
  mouseEvent(e, false);
});
el.pad.addEventListener('pointerup', (e) => {
  if (e.pointerType === 'touch') return touchUp(e, false);
  if (st.connected) mouseEvent(e, false);
});
el.pad.addEventListener('pointercancel', (e) => {
  if (e.pointerType === 'touch') return touchUp(e, true);
  st.mask = 0; flushPtr();
});
el.pad.addEventListener('wheel', onWheel, { passive: false });
el.pad.addEventListener('contextmenu', (e) => e.preventDefault());
['gesturestart', 'gesturechange', 'gestureend'].forEach((n) => document.addEventListener(n, (e) => e.preventDefault()));

// ---------- 키보드 ----------
const SENT = '_'.repeat(24);
function resetKbd() { el.kbd.value = SENT; st.kv = SENT; try { el.kbd.setSelectionRange(SENT.length, SENT.length); } catch (e) { /* 무시 */ } }
let composing = false;
el.kbd.addEventListener('compositionstart', () => { composing = true; });
el.kbd.addEventListener('compositionend', () => { composing = false; });
/** 치던 글자를 그 자리에서 끝냄. 상대의 커서가 옮겨 갈 수 있는 것을 보내기 전에 부름(안 그러면 다음 글자가 새 자리의 글자를 지우고 들어감) */
function settle() {
  if (document.activeElement !== el.kbd) return;
  if (composing) el.kbd.blur();
  resetKbd();
  el.kbd.focus({ preventScroll: true });
}
const keys = desktop() && keyboard({
  box: el.kbd, tap: tapKey, settle, on: () => st.connected,
  mod: (m, down) => { if (st.connected && !st.mods.has(m)) st.rfb.sendKey(modSym[m], null, down); },   // 화면 단추로 눌러 둔 것은 그대로
});
el.kbd.addEventListener('input', () => {
  if (keys) keys.free();
  const nv = el.kbd.value, ov = st.kv;
  let i = 0;
  const max = Math.min(nv.length, ov.length);
  while (i < max && nv[i] === ov[i]) i++;
  for (let k = ov.length - i; k > 0; k--) tapKey(KEY.BackSpace);
  for (const ch of nv.slice(i)) if (keys && ch === '\n') keys.enter(); else typeChar(ch);
  st.kv = nv;
  if (!composing && (nv.length > 90 || nv.length < 8)) resetKbd();
});
if (!keys) el.kbd.addEventListener('keydown', (e) => {   // 글자가 아닌 키(블루투스 키보드 등)
  const map = { Escape: KEY.Escape, Tab: KEY.Tab, ArrowLeft: KEY.Left, ArrowRight: KEY.Right, ArrowUp: KEY.Up, ArrowDown: KEY.Down };
  if (map[e.key] !== undefined) { e.preventDefault(); tapKey(map[e.key]); }
});
el.kbd.addEventListener('focus', () => { st.kbdOpen = true; el.btnKbd.setAttribute('aria-pressed', 'true'); resetKbd(); });
el.kbd.addEventListener('blur', () => { st.kbdOpen = false; el.btnKbd.setAttribute('aria-pressed', 'false'); });
[el.bar, el.keys].forEach((box) => box.addEventListener('mousedown', (e) => { if (keys) e.preventDefault(); }));   // 단추를 눌러도 키보드는 상대에게 이어짐
el.btnKbd.addEventListener('click', () => { if (st.kbdOpen) el.kbd.blur(); else el.kbd.focus({ preventScroll: true }); });

// ---------- 단추 ----------
function setMode(mode, quiet) {
  st.mode = mode; body.dataset.mode = mode;
  el.modePad.setAttribute('aria-pressed', String(mode === 'pad'));
  el.modeDirect.setAttribute('aria-pressed', String(mode === 'direct'));
  try { localStorage.setItem('plop.screen.mode', mode); } catch (e) { /* 저장소 없음 */ }
  if (!quiet) hint(mode === 'pad' ? '밀면 커서가 움직이고, 톡 치면 눌려요' : '톡 친 자리를 바로 눌러요. 밀면 화면이 움직여요');
}
el.modePad.addEventListener('click', () => setMode('pad'));
el.modeDirect.addEventListener('click', () => setMode('direct'));
el.btnView.addEventListener('click', nextView);
el.btnKeys.addEventListener('click', () => {
  el.keys.hidden = !el.keys.hidden;
  el.btnKeys.setAttribute('aria-pressed', String(!el.keys.hidden));
  relayout();
});
el.keys.addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b || !st.connected) return;
  settle();
  if (b.dataset.mod) {
    const m = b.dataset.mod;
    if (st.mods.has(m)) { st.mods.delete(m); st.rfb.sendKey(modSym[m], null, false); b.setAttribute('aria-pressed', 'false'); }
    else { st.mods.add(m); st.rfb.sendKey(modSym[m], null, true); b.setAttribute('aria-pressed', 'true'); }
  } else if (b.dataset.key) tapKey(KEY[b.dataset.key]);
  else if (b.dataset.combo) combo(b.dataset.combo);
});
el.btnQuit.addEventListener('click', () => { st.wantOpen = false; st.creds = null; keep(null); if (st.rfb && st.connected) st.rfb.disconnect(); });
// 손가락으로 쓰는 기기에 붙인 키보드로 친 키는 noVNC 가 보냄. 한 번 치고 나면 눌러 둔 ⌘ 등을 풀어 줌
document.addEventListener('keyup', (e) => {
  if (e.target === el.kbd) return;
  if (!['Meta', 'Alt', 'Control', 'Shift'].includes(e.key)) releaseMods();
}, true);

// ---------- 연결 ----------
function setState(state, title, text) {
  body.dataset.state = state;
  if (title !== undefined) el.gateTitle.textContent = title;
  el.gateText.textContent = text || '';
  el.login.hidden = state !== 'login';
  el.retry.hidden = !(state === 'lost' || state === 'ended');
}

function onFbSize() {
  const c = el.screen.querySelector('canvas');
  if (!c || !c.width || !c.height) return;
  if (c.width === st.fbW && c.height === st.fbH) return;
  const first = !st.fbW;
  st.fbW = c.width; st.fbH = c.height;
  el.screen.style.width = st.fbW + 'px'; el.screen.style.height = st.fbH + 'px';
  buildViews();
  if (first) {
    const touch = body.dataset.pointer !== 'mouse' && matchMedia('(pointer:coarse)').matches;
    const idx = touch && st.views.length > 1 ? 1 : 0;
    const v = st.views[idx];
    moveCur(v.x + v.w / 2, v.y + v.h / 2);
    showView(idx);
  } else {
    // 보는 도중에 Mac 의 화면 구성이 바뀜(모니터 끄기 앱, 모니터 뽑기 등)
    st.mask = 0;
    if (g) { clearTimeout(g.timer); g = touches.size ? { type: 'done' } : null; }
    el.cursor.classList.remove('hold');
    moveCur(st.cur.x, st.cur.y);
    const touch = body.dataset.pointer !== 'mouse' && matchMedia('(pointer:coarse)').matches;
    let idx = 0;
    if (touch && st.views.length > 1) {
      idx = st.views.findIndex((v, i) => i > 0 && st.cur.x >= v.x && st.cur.x < v.x + v.w && st.cur.y >= v.y && st.cur.y < v.y + v.h);
      if (idx < 1) idx = 1;
    }
    showView(idx);
    try { RFB.messages.fbUpdateRequest(st.rfb._sock, false, 0, 0, st.fbW, st.fbH); } catch (e) { /* 곧 다시 그려짐 */ }
    hint('Mac 의 화면 구성이 바뀌어 다시 맞췄어요');
  }
}

// ---------- 그리는 쪽에서 오류가 나면 멈춘 채 두지 않고 다시 연결 ----------
let healAt = [];
function heal(why) {
  console.warn('macview', why);
  if (!st.connected || !st.creds) return;
  const now = Date.now();
  healAt = healAt.filter((t) => now - t < 60000);
  if (healAt.length >= 3) return;          // 1분에 세 번까지만
  healAt.push(now);
  hint('화면을 다시 불러와요');
  st.retries = 0;
  connect();
}
window.addEventListener('error', (e) => {
  const src = String(e.filename || '');
  if (!src || /\/nv\d+\/|app\.js/.test(src)) heal((e.message || 'error') + ' ' + src.split('/').pop() + ':' + (e.lineno || 0));
});
window.addEventListener('unhandledrejection', (e) => heal('rejection ' + String((e.reason && e.reason.message) || e.reason || '')));

const RETRY_MS = [300, 1500, 4000, 8000];
let retryTimer = 0;
function connect() {
  st.wantOpen = true;
  clearTimeout(retryTimer);
  setState('connecting', st.retries ? '다시 연결하는 중' : 'Mac 화면에 연결하는 중', st.authFailed ? '암호가 맞지 않아요. 다시 넣어 주세요.' : '');
  if (st.rfb) { const old = st.rfb; st.rfb = null; try { old.disconnect(); } catch (e) { /* 이미 끊김 */ } }
  el.screen.textContent = '';
  st.fbW = st.fbH = 0; st.connected = false; st.mask = 0; st.mods.clear();
  const opts = { shared: true, credentials: st.creds || {} };
  let rfb;
  try { rfb = new RFB(el.screen, linkChannel(), opts); }
  catch (e) { setState('lost', '연결하지 못했어요', '잠시 뒤에 다시 해 주세요.'); return; }
  st.rfb = rfb;
  rfb.scaleViewport = false; rfb.clipViewport = false; rfb.resizeSession = false;
  rfb.focusOnClick = false; rfb.showDotCursor = false; rfb.background = '#0b0b0b';
  rfb.qualityLevel = 6; rfb.compressionLevel = 2;

  rfb.addEventListener('credentialsrequired', (e) => {
    if (st.rfb !== rfb) return;
    const types = (e.detail && e.detail.types) || ['password'];
    const needUser = types.includes('username');
    const fresh = body.dataset.state !== 'login';      // 같은 물음이 두 번 올 수 있음: 이미 넣고 있는 글자는 지우지 않음
    st.needUser = needUser;
    el.userRow.hidden = !needUser;
    el.passLabel.textContent = needUser ? 'Mac 암호' : '화면 공유 암호';
    setState('login', '암호를 넣어 주세요',
      st.authFailed ? '암호가 맞지 않아요. 다시 넣어 주세요.' : (needUser ? 'Mac 에 로그인할 때 쓰는 이름과 암호예요.' : 'Mac 의 화면 공유에 정해 둔 암호예요.'));
    if (fresh) el.pass.value = '';
    if (fresh) setTimeout(() => (needUser && !el.user.value ? el.user : el.pass).focus(), 50);
  });
  rfb.addEventListener('securityfailure', () => {
    if (st.rfb !== rfb) return;
    st.authFailed = true; st.creds = null; keep(null);
  });
  rfb.addEventListener('connect', () => {
    if (st.rfb !== rfb) return;
    st.connected = true; st.authFailed = false; st.everOpen = true;
    setTimeout(() => { if (st.rfb === rfb && st.connected) st.retries = 0; }, 6000);   // 한동안 잘 붙어 있으면 다시 셈
    keep(st.creds);
    setState('connected');
    onFbSize();
    const c = el.screen.querySelector('canvas');
    if (c && window.ResizeObserver) new ResizeObserver(onFbSize).observe(c);
    setMode(st.mode, true);
    settle();                                                 // 끊긴 사이에 치던 글자는 상대에게 없음
    if (keys) el.kbd.focus({ preventScroll: true });
    if (!st.helped && body.dataset.pointer !== 'mouse' && matchMedia('(pointer:coarse)').matches) {
      st.helped = true;
      hint(st.mode === 'pad' ? '밀면 커서 이동, 톡 치면 누르기, 두 손가락으로 확대와 스크롤' : '톡 친 자리를 눌러요. 두 손가락으로 확대와 스크롤', 5200);
    }
  });
  rfb.addEventListener('disconnect', () => {
    if (st.rfb !== rfb) return;
    st.connected = false; st.mask = 0; st.rfb = null;
    el.keys.hidden = true; el.btnKeys.setAttribute('aria-pressed', 'false');
    if (document.activeElement === el.kbd) el.kbd.blur();
    if (st.refused) { const t = st.refused; st.refused = ''; setState('lost', t[0], t[1]); return; }
    if (st.authFailed) { connect(); return; }                 // 암호를 다시 묻기
    if (body.dataset.state === 'login' && st.wantOpen) return;   // 암호 칸을 오래 열어 둬서 Mac 이 끊음: 칸은 그대로 두고 넣으면 새로 붙음
    if (!st.wantOpen) { setState('ended', '연결을 끊었어요', ''); return; }
    // 한 번이라도 붙었던 탭이면 잠깐 끊겨도 스스로 다시 붙음(조금씩 간격을 늘려 네 번까지)
    if (st.everOpen && st.creds && st.retries < RETRY_MS.length && !document.hidden) {
      const wait = RETRY_MS[st.retries++];
      setState('connecting', '다시 연결하는 중', '');
      clearTimeout(retryTimer);
      retryTimer = setTimeout(() => { if (st.wantOpen && !st.connected) connect(); }, wait);
      return;
    }
    setState('lost', st.everOpen ? '연결이 끊겼어요' : '연결하지 못했어요',
      st.everOpen ? '' : 'Mac 이 켜져 있는지, 화면 공유가 켜져 있는지 확인해 주세요.');
  });
}

el.login.addEventListener('submit', (e) => {
  e.preventDefault();
  const creds = { password: el.pass.value };
  if (st.needUser) creds.username = el.user.value.trim();
  if (!creds.password || (creds.username !== undefined && !creds.username)) return;
  st.creds = creds; st.authFailed = false; st.retries = 0;
  el.pass.blur();
  setState('connecting', '확인하는 중', '');
  if (st.rfb) st.rfb.sendCredentials(creds); else connect();
});
el.retry.addEventListener('click', () => { st.retries = 0; connect(); });

document.addEventListener('visibilitychange', () => {
  if (!document.hidden && !st.connected && st.wantOpen && body.dataset.state === 'lost') { st.retries = 0; connect(); }
});
function onViewport() {
  const vv = window.visualViewport;
  const kb = vv ? Math.max(0, window.innerHeight - vv.height - vv.offsetTop) : 0;
  document.documentElement.style.setProperty('--kb', kb + 'px');
  requestAnimationFrame(relayout);
}
window.addEventListener('resize', onViewport);
window.addEventListener('orientationchange', onViewport);
if (window.visualViewport) { visualViewport.addEventListener('resize', onViewport); visualViewport.addEventListener('scroll', onViewport); }

// 이 Mac 의 사용자 이름을 미리 채우고, 이 plop 화면에서 방금 넣었던 암호가 있으면 다시 묻지 않습니다.
st.creds = kept();
fetch('status', { cache: 'no-store' }).then((r) => r.json()).then((c) => {
  if (c.user && !el.user.value) el.user.value = c.user;
  for (const m in c.keys || {}) if (modSym[m] && KEY[c.keys[m]]) modSym[m] = KEY[c.keys[m]];
}).catch(() => {}).then(() => {
  setMode(st.mode, true);
  if (keys) setPointerKind('mouse');
  onViewport();
  connect();
});
window.__plop = st;   // 시험용

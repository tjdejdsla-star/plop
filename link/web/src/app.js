// plop web shell: pairs this browser with a Mac, keeps the tunnel open, and runs the Mac's own plop page
// in a frame. The service worker hands every request from that frame to this page, which sends it through the tunnel.
import { Link, Refused, parsePair, myKey, kvGet, kvSet } from "./client.js";

const W = {
  ko: {
    title: "Mac 과 연결",
    sub: "Mac 의 plop 에서 ‘폰 연결’을 열고 ‘새 기기 연결’을 누른 뒤 ‘브라우저’를 골라 주세요. 나온 QR 을 이 기기 카메라로 찍으면 바로 이어져요.",
    ios: "Safari 는 오래 열지 않은 사이트의 저장 내용을 지울 수 있어요. 공유 단추로 홈 화면에 추가해 두면 연결이 지켜져요.",
    paste: "QR 을 찍을 수 없으면 Mac 화면의 연결 글을 붙여 넣어 주세요.",
    ph: "plop://pair#…", go: "연결", cam: "카메라로 찍기", stop: "그만두기",
    foot: "가입은 필요 없어요. 주고받는 내용은 이 브라우저와 Mac 만 풀 수 있어요.",
    finding: "Mac 찾는 중", locking: "잠긴 길 만드는 중", done: "연결됨",
    offT: "Mac 과 이어지지 않아요", offS: "Mac 이 꺼져 있거나 plop 이 멈췄어요. 켜지면 저절로 이어요.",
    retry: "다시 시도", forget: "이 연결 지우기", sure: "한 번 더 누르면 지워요",
    bad: "plop 연결 글이 아니에요. QR 아래 글을 통째로 붙여 넣어 주세요.",
    "pair-expired": "QR 시간이 지났어요. Mac 에서 다시 띄워 주세요.",
    "unknown-device": "이 Mac 에서 이 브라우저 연결이 끊겼어요. Mac 에서 새 QR 을 띄워 다시 찍어 주세요.",
    "too-many-devices": "이 Mac 에 연결된 기기가 너무 많아요. Mac 에서 안 쓰는 기기를 끊어 주세요.",
    forgotten: "Mac 에서 이 브라우저 연결을 끊었어요. 다시 쓰려면 새 QR 을 찍어 주세요.",
    offline: "Mac 이 꺼져 있거나 plop 이 멈췄어요.",
    nosupport: "이 브라우저에서는 연결할 수 없어요. Safari·Chrome·Firefox 최신판의 보통 창에서 열어 주세요.",
    camErr: "카메라를 쓸 수 없어요. 연결 글을 붙여 넣어 주세요.",
  },
  en: {
    title: "Connect to your Mac",
    sub: "In plop on your Mac, open ‘Connect a phone’, choose ‘Connect a device’, then ‘Browser’. Scan the QR code with this device’s camera and you’re in.",
    ios: "Safari may clear data of sites you haven’t opened for a while. Add this page to your Home Screen from the Share button to keep the connection.",
    paste: "Can’t scan? Paste the pairing text shown on your Mac.",
    ph: "plop://pair#…", go: "Connect", cam: "Scan with camera", stop: "Stop",
    foot: "No account needed. Only this browser and your Mac can read what passes between them.",
    finding: "Looking for your Mac", locking: "Setting up an encrypted link", done: "Connected",
    offT: "Can’t reach your Mac", offS: "Your Mac is off or plop has stopped. It reconnects on its own when it’s back.",
    retry: "Try again", forget: "Forget this connection", sure: "Tap again to forget",
    bad: "That isn’t a plop pairing text. Paste everything shown under the QR code.",
    "pair-expired": "This QR code has expired. Show a new one on your Mac.",
    "unknown-device": "Your Mac removed this browser. Show a new QR code on your Mac and scan it again.",
    "too-many-devices": "Too many devices are connected to this Mac. Remove one you don’t use on your Mac.",
    forgotten: "Your Mac removed this browser. Scan a new QR code to use it again.",
    offline: "Your Mac is off or plop has stopped.",
    nosupport: "This browser can’t connect. Open this page in a normal window of a recent Safari, Chrome or Firefox.",
    camErr: "The camera isn’t available. Paste the pairing text instead.",
  },
};
const lang = ((navigator.languages && navigator.languages[0]) || navigator.language || "en").slice(0, 2) === "ko" ? "ko" : "en";
const T = W[lang];
document.documentElement.lang = lang;
const $ = (id) => document.getElementById(id);

function deviceName() {
  const u = navigator.userAgent;
  const b = /Edg\//.test(u) ? "Edge" : /SamsungBrowser/.test(u) ? "Samsung Internet" : /Firefox|FxiOS/.test(u) ? "Firefox"
    : /Chrome|CriOS/.test(u) ? "Chrome" : /Safari/.test(u) ? "Safari" : "Browser";
  const o = /iPhone/.test(u) ? "iPhone" : /iPad/.test(u) || (/Macintosh/.test(u) && navigator.maxTouchPoints > 1) ? "iPad"
    : /Android/.test(u) ? "Android" : /Mac OS X|Macintosh/.test(u) ? "Mac" : /Windows/.test(u) ? "Windows" : /Linux/.test(u) ? "Linux" : "";
  return o ? b + " · " + o : b;
}
const INFO = { name: deviceName(), kind: "web", app: "plop-web/1", lang };

let link = null, mac = null, me = null, waiters = [], retryT = null, tries = 0, frame = null;

// ---------------------------------------------------------------- screens
function show(which) {
  for (const id of ["pair", "off", "busy"]) $(id).hidden = id !== which;
  document.body.classList.toggle("running", which === "run");
  $("card").hidden = which === "run";
}
function say(id, text) { const e = $(id); e.textContent = text || ""; e.hidden = !text; }
function fill() {
  document.querySelectorAll("[data-t]").forEach((e) => { e.textContent = T[e.dataset.t]; });
  $("code").placeholder = T.ph;
}

// ---------------------------------------------------------------- tunnel life
function ready() {
  for (const w of waiters) w(true);
  waiters = [];
}
function whenOpen(ms) {
  if (link && link.open) return Promise.resolve(true);
  return new Promise((ok) => { const f = (v) => ok(v); waiters.push(f); setTimeout(() => { waiters = waiters.filter((x) => x !== f); ok(false); }, ms); });
}
async function open(pair) {
  const l = new Link(mac, me, INFO);
  const hello = await l.connect(pair);
  link = l;
  tries = 0;
  const upd = Object.assign({}, mac, { device: hello.device, n: hello.mac || mac.n });
  if (hello.relay && /^https:\/\//.test(hello.relay)) upd.relay = hello.relay.replace(/\/+$/, "");
  delete upd.t;
  mac = upd;
  await kvSet("mac", mac);
  l.onclose = (why) => {
    if (link !== l) return;
    link = null;
    if (why === "forgotten") return lost("forgotten");
    again(300);
  };
  ready();
  try { navigator.storage && navigator.storage.persist && navigator.storage.persist(); } catch {}
  return hello;
}
function again(ms) {
  clearTimeout(retryT);
  retryT = setTimeout(async () => {
    if (link && link.open) return;
    try {
      await open(null);
      if (!frame) run(); else show("run");
    } catch (e) {
      if (e instanceof Refused) return lost(e.why);
      tries++;
      if (!frame) { show("off"); }
      again(Math.min(15000, 1000 * 2 ** Math.min(tries, 4)));
    }
  }, ms);
}
async function lost(why) {
  clearTimeout(retryT);
  link = null; mac = null;
  await kvSet("mac", undefined);
  if (frame) { frame.remove(); frame = null; }
  show("pair");
  say("err", why ? (T[why] || T.offline) : "");
}

// ---------------------------------------------------------------- the Mac's plop page
function run() {
  show("run");
  if (frame) return;
  frame = document.createElement("iframe");
  frame.id = "plop";
  frame.title = "plop";
  frame.setAttribute("allow", "clipboard-read; clipboard-write; microphone; camera; fullscreen");
  frame.src = "/_/";
  document.body.appendChild(frame);
  frame.addEventListener("load", () => { try { frame.contentWindow.focus(); } catch {} });
  // Mirror the page's tab title and icon.
  setInterval(() => {
    try {
      const d = frame && frame.contentDocument;
      if (!d) return;
      if (d.title && document.title !== d.title) document.title = d.title;
      const ic = d.querySelector('link[rel~="icon"]');
      const mine = document.querySelector('link[rel~="icon"]');
      if (ic && mine && ic.href && mine.href !== ic.href) mine.href = ic.href;
    } catch {}
  }, 1500);
}

// Requests from the frame, handed over by the service worker.
navigator.serviceWorker && (navigator.serviceWorker.onmessage = async (e) => {
  const d = e.data, port = e.ports && e.ports[0];
  if (!d || d.type !== "req" || !port) return;
  if (!(await whenOpen(9000))) {
    port.postMessage({ t: "head", s: 503, h: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" } });
    port.postMessage({ t: "data", b: new TextEncoder().encode('{"ok":false,"error":"mac-offline"}').buffer });
    port.postMessage({ t: "end" });
    return;
  }
  const l = link;
  let id = 0;
  try {
    id = l.start(d.m, d.p, d.h, d.body, (x) => {
      if (x.t === "data") port.postMessage({ t: "data", b: x.b.buffer }, [x.b.buffer]);
      else port.postMessage(x);
      if (x.t === "end" || x.t === "err") port.close();
    });
  } catch (err) {
    port.postMessage({ t: "err", msg: "send" });
    return;
  }
  port.onmessage = (m) => { if (m.data && m.data.t === "cancel") l.cancel(id); };
});

// ---------------------------------------------------------------- pairing
async function pairWith(text) {
  const p = parsePair(text);
  say("err", "");
  if (!p) return say("err", T.bad);
  history.replaceState(null, "", "/");
  mac = { k: p.k, r: p.r, u: p.u, n: p.n };
  $("go").disabled = true;
  say("prog", T.finding);
  try {
    setTimeout(() => { if ($("go").disabled && !link) say("prog", T.locking); }, 700);
    await open(p.t);
    say("prog", T.done);
    run();
  } catch (e) {
    mac = null;
    say("prog", "");
    say("err", e instanceof Refused ? (T[e.why] || e.why) : T.offline);
  } finally {
    $("go").disabled = false;
  }
}

let camStream = null;
async function scan() {
  try {
    const det = new BarcodeDetector({ formats: ["qr_code"] });
    camStream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
    const v = $("video");
    v.srcObject = camStream; v.hidden = false; $("camstop").hidden = false; $("cam").hidden = true;
    await v.play();
    while (camStream) {
      const codes = await det.detect(v).catch(() => []);
      const hit = codes.map((c) => c.rawValue).find((t) => parsePair(t));
      if (hit) { stopCam(); return pairWith(hit); }
      await new Promise((r) => setTimeout(r, 250));
    }
  } catch { stopCam(); say("err", T.camErr); }
}
function stopCam() {
  if (camStream) camStream.getTracks().forEach((t) => t.stop());
  camStream = null; $("video").hidden = true; $("camstop").hidden = true; $("cam").hidden = !("BarcodeDetector" in window);
}

// ---------------------------------------------------------------- start
async function boot() {
  fill();
  const frag = location.hash.length > 1 ? location.hash : "";
  if (frag) history.replaceState(null, "", "/");     // never keep the pairing token in history
  if (!("serviceWorker" in navigator) || !window.indexedDB || !window.WebSocket || !crypto.subtle) {
    show("pair"); $("form").hidden = true; return say("err", T.nosupport);
  }
  try {
    await navigator.serviceWorker.register("/sw.js", { scope: "/" });
    await navigator.serviceWorker.ready;
    me = await myKey();
    mac = await kvGet("mac");
  } catch {
    show("pair"); $("form").hidden = true; return say("err", T.nosupport);
  }
  $("cam").hidden = !("BarcodeDetector" in window);
  const ios = /iPhone|iPad/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  $("ios").hidden = !(ios && !navigator.standalone);
  $("go").onclick = () => pairWith($("code").value);
  $("code").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); pairWith($("code").value); } });
  $("cam").onclick = scan;
  $("camstop").onclick = stopCam;
  $("retry").onclick = () => { tries = 0; say("offerr", ""); again(0); };
  let sure = 0;
  $("forget").onclick = (e) => {
    if (Date.now() - sure > 3000) { sure = Date.now(); e.target.textContent = T.sure; return; }
    lost("");
  };
  window.addEventListener("online", () => { if (!link) again(0); });
  document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible" && mac && !(link && link.open)) again(0); });

  if (frag && parsePair(frag)) return show("pair"), pairWith(frag);
  if (!mac) return show("pair");
  show("busy");
  say("busymsg", T.finding);
  again(0);
}
boot();

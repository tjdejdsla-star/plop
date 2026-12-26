/* plop 화면 글을 사용자 언어로 (i18n-1210).
   화면 글은 한국어 원문 그대로 두고, 이 파일이 사전(/i18n/<언어>.json)으로 바꿔 보여 준다.
   - 한국어면 아무것도 하지 않는다(사전도 받지 않음).
   - 글자 마디와 placeholder·title·aria-label·alt 를 바꾸고, 뒤에 새로 그려지는 글도 지켜보다 바꾼다.
   - JS 에서 바로: plopT("원문 {1}", 값) · await plopI18n.ready
   - 언어: 주소의 ?lang= → plop 설정(GET /i18n, 앱에서 고른 언어) → 브라우저 언어.
   - 사전에서 틀({1} {2})로 맞추는 법은 서버(i18n.py)와 같다. */
(function () {
  "use strict";
  var HAN = /[가-힣]/;
  var NAME = /^(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun|Mac|Google|Claude|Gemini|Codex|Super|Settings|Studio)\b/;   // 문장 가운데서도 크게 쓰는 이름
  var DAYS = /^([월화수목금토일](?:·[월화수목금토일])+)(?:요일)?$/;   // "월·수·금"
  var ATTRS = ["placeholder", "title", "aria-label", "alt"];
  var st = { lang: "ko", exact: null, tpl: [], cache: new Map(), on: false };
  var base = (window.PLOP_API || "");

  function esc(s) { return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }
  function pick(v, n) {
    if (v && typeof v === "object") return (n != null && Number(String(n).replace(/,/g, "")) === 1 ? (v.one || v.other) : (v.other || v.one)) || "";
    return String(v);
  }
  // 자리와 말이 이어진 짧은 틀("{1} 메모", "오늘 {1}", "{1}으로 바꾸기"). 사용자가 적은 글도 이 꼴이라 다 옮겨질 때만 쓴다(서버의 i18n.py 와 같게)
  function tied(k) { return /[가-힣]\s?\{\d+\}|\{\d+\}\s?[가-힣]/.test(k) && (k.replace(/\{\d+\}/g, "").match(/[가-힣]/g) || []).length < (/기$/.test(k) ? 6 : 5); }
  function load(strings) {
    var exact = new Map(), tpl = [];
    Object.keys(strings || {}).forEach(function (k) {
      var v = strings[k];
      if (!v || k.charAt(0) === "_") return;
      if (/\{\d+\}/.test(k)) {
        var parts = k.split(/\{(\d+)\}/), rx = "", lits = [], order = [];
        for (var i = 0; i < parts.length; i++) {
          if (i % 2 === 0) { rx += esc(parts[i]); if (parts[i].trim()) lits.push(parts[i]); }
          else { rx += "([\\s\\S]+?)"; order.push(parts[i]); }
        }
        var w = lits.reduce(function (a, b) { return a + b.length; }, 0);
        var anchor = lits.length ? lits.reduce(function (a, b) { return b.length > a.length ? b : a; }).trim() : "";
        exact.set(k, v);
        try { tpl.push({ rx: new RegExp("^" + rx + "$"), v: v, w: w, anchor: anchor, order: order, tied: tied(k) }); } catch (e) {}
      } else exact.set(k, v);
    });
    tpl.sort(function (a, b) { return b.w - a.w; });
    st.exact = exact; st.tpl = tpl; st.cache.clear();
  }
  function one(s, depth) {
    var hit = st.exact.get(s);
    if (hit != null) return pick(hit);
    var days = DAYS.exec(s);
    if (days) return days[1].split("·").map(function (x) { return pick(st.exact.get(x + "요일") || x).slice(0, 3); }).join(", ");
    var m = /^((?:[\s\-•·*>#\])]|\d+[.)](?=\s))*)([\s\S]*?)([\s.。:：…!?]*)$/.exec(s);
    if (m && m[2] && m[2] !== s) {
      hit = st.exact.get(m[2]);
      if (hit != null) return m[1] + pick(hit) + m[3];
      hit = st.exact.get(m[2] + m[3].trim());
      if (hit != null) return m[1] + pick(hit);
    }
    if (depth > 3) return null;
    var size = (s.match(/[가-힣]/g) || []).length;   // 한글 글자만 센다(영어 시각·이름이 길게 들어가도 틀에 걸리게)
    for (var i = 0; i < st.tpl.length; i++) {
      var t = st.tpl[i];
      if (t.anchor && s.indexOf(t.anchor) < 0) continue;
      if (t.w < 0.35 * size || (t.w < 2 && size > 4)) continue;
      var mm = t.rx.exec(s);
      if (!mm) continue;
      var g = {}, across = false;
      t.order.forEach(function (name, j) { if (!(name in g)) g[name] = mm[j + 1]; if (/\n|\s·\s/.test(mm[j + 1] || "")) across = true; });
      if (across) continue;   // 자리 하나가 " · "·줄바꿈을 넘으면 이어 붙인 글 → 나눠 옮기기에 맡김
      var res = fill(t.v, g, depth);
      if (t.tied && hanOut(res)) continue;   // 적어 둔 "지민이 상담 준비" 를 "Prepare 지민이 상담" 으로 바꾸지 않게
      return res;
    }
    return null;
  }
  function fill(v, g, depth) {
    var num = null;
    Object.keys(g).sort().forEach(function (k) { if (num == null && /^\s*[\d.,]+\s*$/.test(g[k])) num = g[k]; });
    return pick(v, num).replace(/\{(\d+)\}/g, function (all, k, at, whole) {
      var x = g[k]; if (x == null) return all;
      x = x.replace(PTAIL, "$1");
      if (at > 0 && "'\"‘“「『".indexOf(whole.charAt(at - 1)) >= 0) return x;   // 따옴표 안 자리는 제목·이름이라 그대로
      return HAN.test(x) ? mid(tr(x, depth + 1), at, whole, x) : x;
    });
  }
  // 옮긴 조각이 문장 가운데 들어가면 첫 글자를 작게("...use it all up Tomorrow night" → "tomorrow night"). "Mac"·"Claude"·"Mon" 같은 이름은 그대로
  function mid(x, at, whole, was) {
    if (at > 0 && /[^\s.!?:]\s*$/.test(whole.slice(0, at)) && /^[A-Z][a-z]/.test(x) && !/^[A-Za-z]/.test(was) && !NAME.test(x)) return x.charAt(0).toLowerCase() + x.slice(1);
    return x;
  }
  var PTAIL = /^([\s\S]*[A-Za-z0-9)\]」』"'])\s?(?:이|가|은|는|을|를|에게|에게서|에|에서|로|으로|와|과|의|랑|이랑|도|만|께|한테|이에요|예요|이야|야|이고|고)$/;
  var QUOTED = /「[^」]*」|『[^』]*』|'[^'\n]{1,60}'|"[^"\n]{1,60}"|“[^”\n]{1,60}”|`[^`\n]*`/g;
  function hanOut(s) { var m = s.replace(QUOTED, "").match(/[\uac00-\ud7a3]/g); return m ? m.length : 0; }
  // 문장 끝 뒤의 빈칸에서 나눈다. 뒤돌아보는 정규식은 Safari 16.3 까지가 읽지 못해 화면 전체가 멈춘다
  var SENT = /([요다.?!])(\s+)/g, SPLITS = [/(\n)/, /(\s+·\s+|\s+—\s+|\s+-\s+)/, SENT, /(:\s+|,\s+)/];
  function split(s, depth, lv) {
    if (lv >= SPLITS.length) return s;
    var parts = SPLITS[lv] === SENT ? s.replace(SENT, "$1\0$2\0").split("\0") : s.split(SPLITS[lv]);
    if (parts.length === 1) return split(s, depth, lv + 1);
    return parts.map(function (p, i) {
      if (i % 2 === 1 || !HAN.test(p)) return p;
      var r = one(p, depth);
      return r != null ? r : split(p, depth, lv + 1);
    }).join("");
  }
  function tr(s, depth) {
    if (!st.on || !s || !HAN.test(s)) return s;
    var c = st.cache.get(s);
    if (c != null) return c;
    var lead = /^\s*/.exec(s)[0], trail = /\s*$/.exec(s)[0], core = s.trim();
    var r = one(core, depth || 0);
    if (r == null) { r = split(core, depth || 0, 0); if (hanOut(r) > 0.15 * Math.max(1, hanOut(core))) r = core; }
    else if (hanOut(r) && core.search(SENT) >= 0) {   // "받는 곳: {1}." 이 뒤 문장까지 삼켰을 수 있다: 문장마다 옮긴 쪽이 한글이 덜 남으면 그쪽
      var each = split(core, depth || 0, 2);
      if (hanOut(each) < hanOut(r)) r = each;
    }
    r = lead + r + trail;
    if (st.cache.size > 20000) st.cache.clear();
    st.cache.set(s, r);
    return r;
  }
  function T(s) {
    var args = Array.prototype.slice.call(arguments, 1);
    var src = String(s == null ? "" : s);
    var out = src;
    if (st.on) {
      var hit = args.length ? st.exact.get(src) : null;
      if (hit && typeof hit === "object") {
        var num = null;
        for (var i = 0; i < args.length; i++) if (num == null && /^\s*[\d.,]+\s*$/.test(String(args[i]))) num = args[i];
        out = pick(hit, num);
      } else out = tr(src);
    }
    return args.length ? out.replace(/\{(\d+)\}/g, function (a, k) { var v = args[k - 1]; return v == null ? a : String(v); }) : out;
  }
  var SKIP = { SCRIPT: 1, STYLE: 1, TEXTAREA: 1, CODE: 1, PRE: 1, NOSCRIPT: 1 };
  function keep(el) { return el && el.closest && el.closest("[data-i18n-keep],[contenteditable=true],.i18n-keep"); }
  // 옮기기 전 글. 앱이 그 자리에 새 글을 쓰면 옮긴 글과 달라져 저절로 버려진다
  var was = new WeakMap();
  function source(n) {
    if (n.nodeType === 3) { var w = was.get(n); return w && w.now === n.nodeValue ? w.src : n.nodeValue; }
    var s = "";
    for (var c = n.firstChild; c; c = c.nextSibling) s += source(c);
    return s;
  }
  function node(n) {
    if (n.nodeType === 3) {
      var p = n.parentNode;
      if (!p || SKIP[p.nodeName] || keep(p)) return;
      var v = n.nodeValue;
      if (HAN.test(v)) { var t = tr(v); if (t !== v) { n.nodeValue = t; was.set(n, { src: v, now: t }); } }
    } else if (n.nodeType === 1) {
      if (keep(n)) return;
      for (var i = 0; i < ATTRS.length; i++) {
        var a = n.getAttribute(ATTRS[i]);
        if (a && HAN.test(a)) { var t2 = tr(a); if (t2 !== a) n.setAttribute(ATTRS[i], t2); }
      }
      if (SKIP[n.nodeName]) return;   // 입력칸 안 글·코드는 그대로, 안내 글(placeholder)만 바꿈
      if (n.nodeName === "INPUT" && (n.type === "button" || n.type === "submit") && HAN.test(n.value)) n.value = tr(n.value);
      if (n.shadowRoot) observe(n.shadowRoot);
      for (var c = n.firstChild; c; c = c.nextSibling) node(c);
    } else if (n.nodeType === 11) {
      for (var c2 = n.firstChild; c2; c2 = c2.nextSibling) node(c2);
    }
  }
  var seenRoots = new WeakSet();
  // 화면이 원문을 되돌려 놓고 여기서 또 옮기기를 되풀이하면 창이 굳는다. 한 자리가 쉴 새 없이 바뀌면 잠깐 두었다가 옮긴다
  var often = new WeakMap();
  function calm(el) {
    var now = Date.now(), o = often.get(el);
    if (!o || now - o.at > 1000) often.set(el, o = { at: now, n: 0 });
    if (++o.n < 200) return true;
    if (o.n === 200) setTimeout(function () { often.delete(el); if (st.on) node(el); }, 1000);
    return false;
  }
  function observe(root) {
    // 문서와 그림자 뿌리(open shadowRoot)마다 한 번씩: 지금 글을 바꾸고, 뒤에 새로 그려지는 글도 지켜본다
    if (!root || seenRoots.has(root)) return;
    seenRoots.add(root);
    node(root);
    new MutationObserver(function (list) {
      var go = new Map();
      for (var i = 0; i < list.length; i++) {
        var r = list[i];
        if (!go.has(r.target)) go.set(r.target, calm(r.target));
        if (!go.get(r.target)) continue;
        if (r.type === "characterData") node(r.target);
        else if (r.type === "attributes") node(r.target);
        else for (var j = 0; j < r.addedNodes.length; j++) node(r.addedNodes[j]);
      }
    }).observe(root, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRS });
  }
  var pend = [];
  function watch() {
    observe(document.body);
    while (pend.length) observe(pend.shift());
    if (HAN.test(document.title)) document.title = tr(document.title);
  }
  // 나중에 붙는 그림자 뿌리도 놓치지 않게 (넓은 화면 #wd 등)
  if (window.Element && Element.prototype.attachShadow && !Element.prototype.attachShadow._i18n) {
    var _att = Element.prototype.attachShadow;
    Element.prototype.attachShadow = function (o) {
      var r = _att.call(this, o);
      if (o && o.mode === "open") setTimeout(function () { if (st.on) observe(r); else pend.push(r); }, 0);
      return r;
    };
    Element.prototype.attachShadow._i18n = true;
  }
  // 막 켜졌거나 바쁜 서버가 한 번 답하지 못해도 잠깐 뒤 다시 묻는다. 그만두면 창을 닫을 때까지 한국어로 남는다
  function get(path, left, how) {
    return fetch(base + path, how).then(function (r) { if (!r.ok) throw r.status; return r.json(); })
      .catch(function (e) {
        if (!left) throw e;
        return new Promise(function (go) { setTimeout(go, 1500 / left); }).then(function () { return get(path, left - 1, how); });
      });
  }
  function want() {
    var q = new URLSearchParams(location.search).get("lang");
    if (q) return Promise.resolve(q);
    return get("/i18n", 3, { cache: "no-store" })
      .then(function (d) { return d.lang || d.home; })
      .catch(function () { return (navigator.language || "ko"); });
  }
  var ready = want().then(function (code) {
    code = String(code || "ko").slice(0, 2).toLowerCase();
    st.lang = code;
    document.documentElement.lang = code;
    if (code === "ko") return code;
    return get("/i18n/" + code + ".json", 6).then(function (d) {
      load(d.strings || {}); st.on = true;
      if (document.body) watch(); else document.addEventListener("DOMContentLoaded", watch);
      return code;
    }).catch(function () { return "ko"; });
  });
  window.plopT = T;
  window.plopI18n = { ready: ready, t: T, source: source, watch: function (root) { if (st.on) observe(root); }, lang: function () { return st.lang; }, load: load, on: function (v) { st.on = !!v; } };
})();

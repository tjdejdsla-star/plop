// 페이지 안에서 도는 것. 통째로 넘겨지므로 이 함수 밖의 것을 쓰지 않는다.
// 하는 일은 넷뿐이다: 보기(read, text), 누르기(click), 적기(fill, enter), 내리기(scroll). 받은 스크립트를 돌리는 길은 없다.
export function page(ask) {
  const own = (globalThis.plopSeen ||= { of: new Map(), ref: new WeakMap(), wrote: new WeakMap(), next: Math.floor(Math.random() * 9e5 + 1e5) * 1000 });
  const NATIVE = 'a[href],button,input,select,textarea,summary';
  const ROLES = 'button link menuitem menuitemcheckbox menuitemradio tab option switch checkbox radio treeitem combobox'.split(' ');
  const PLAIN = 'textbox text email tel url search number date time month week datetime-local color range'.split(' ');
  const MOST = 600;
  const LONG = 1000;

  const up = (el) => el.parentElement || (el.getRootNode() instanceof ShadowRoot ? el.getRootNode().host : null);
  const near = (el, css) => {
    for (let e = el; e; e = up(e)) if (e.matches(css)) return e;
    return null;
  };
  const edits = (el) => el.isContentEditable && !(up(el) && up(el).isContentEditable);
  const inside = (el) => el.shadowRoot || (el instanceof HTMLElement && chrome.dom ? chrome.dom.openOrClosedShadowRoot(el) : null);

  // 그림 글꼴이 낱말(send, menu 같은 것) 대신 그림 하나를 그리나. 글꼴 이름은 페이지가 아무렇게나 지으므로 글자 하나만 한 너비인지 재어 본다
  function drawn(style, text) {
    if (!/icon|symbol|awesome/i.test(style.fontFamily) || !/^[\w\s-]*$/.test(text)) return false;
    const pen = (own.pen ||= document.createElement('canvas').getContext('2d'));
    pen.font = `${style.fontStyle} ${style.fontWeight} 100px ${style.fontFamily}`;
    return pen.measureText(text.trim()).width <= 130;
  }

  // 화면에 보이는 글. 그림으로 보이는 글자는 뺀다
  function seen(el) {
    let out = '';
    const extra = (n, which) => (/^"(.*)"$/.exec(getComputedStyle(n, which).content) || ['', ''])[1];
    const walk = (n) => {
      if (out.length > LONG) return;
      if (n.nodeType === 3) {
        const s = getComputedStyle(n.parentElement || el);
        if (s.visibility === 'visible' && !drawn(s, n.data)) out += n.data;
        return;
      }
      if (n.nodeType !== 1 || /^(script|style|noscript|template)$/i.test(n.tagName)) return;
      const s = getComputedStyle(n);
      if (s.display === 'none') return;
      const gap = s.display.startsWith('inline') ? '' : ' ';
      out += gap + extra(n, '::before');
      if (n.tagName === 'IMG') out += ' ' + n.alt + ' ';
      if (/^(input|select|textarea)$/i.test(n.tagName) && n !== el) out += ' ';
      else for (const c of (inside(n) || n).childNodes) walk(c);
      out += extra(n, '::after') + gap;
    };
    walk(el);
    return out.replace(/\s+/g, ' ').trim();
  }

  function labelled(el) {
    const by = (el.getAttribute('aria-labelledby') || '').split(/\s+/).filter(Boolean);
    const text = by.map((id) => el.getRootNode().getElementById?.(id)).filter(Boolean).map(seen).join(' ').trim();
    return text || (el.getAttribute('aria-label') || '').trim();
  }

  // 적는 칸의 이름은 이름표로만 짓는다. 속에 적힌 말은 이름이 아니다
  function field(el) {
    const tags = [...(el.labels || [])].map(seen).join(' ').trim();
    const said = [labelled(el), tags].filter(Boolean);
    const all = said.length ? said : [el.placeholder || el.getAttribute('aria-placeholder') || el.getAttribute('data-placeholder'), el.title];
    return [...new Set(all.filter(Boolean))].join(' ') || el.name || el.id || '';
  }

  // 보이는 글과 숨은 이름이 다르면 둘 다 알린다
  function named(el) {
    if (posing(el)) return [...new Set([el.value || el.placeholder, field(el)])].filter(Boolean).join(' ');
    const shown = el.tagName === 'INPUT' ? el.value || el.alt || (el.type === 'submit' ? '제출' : '') : seen(el) || (showing(el) ? '' : el.textContent.replace(/\s+/g, ' ').trim());
    const said = labelled(el);
    if (!shown || !said) return shown || said || (el.title || '').trim() || (el.querySelector('svg title') || {}).textContent || '';
    if (shown.includes(said)) return shown;
    return said.includes(shown) ? said : `${shown} (${said})`;
  }

  // 글 칸의 꼴을 한 단추: 적을 수 없거나, 손가락 모양이 뜨거나, 이름표 없이 말이 적혀 있다(plop 이 적은 말은 빼고)
  function posing(el) {
    if (!(el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && [...PLAIN, 'password'].includes(el.type) && el.type !== 'range')) ) return false;
    return el.readOnly || getComputedStyle(el).cursor === 'pointer' || (el.value && !field(el) && own.wrote.get(el) !== el.value);
  }

  function role(el) {
    const tag = el.tagName.toLowerCase();
    const type = (el.type || '').toLowerCase();
    if (posing(el)) return 'button';
    if (tag === 'input') {
      if (type === 'checkbox' || type === 'radio') return type;
      if (type === 'search') return 'searchbox';
      if (type === 'number') return 'spinbutton';
      if (type === 'range') return 'slider';
      return ['submit', 'button', 'reset', 'image'].includes(type) ? 'button' : el.getAttribute('role') === 'searchbox' ? 'searchbox' : 'textbox';
    }
    if (tag === 'select') return 'combobox';
    if (tag === 'textarea' || edits(el)) return 'textbox';
    if (tag === 'button' || tag === 'summary') return 'button';
    const says = (el.getAttribute('role') || '').toLowerCase();
    if (tag === 'a' && el.href) return ['menuitem', 'tab', 'option'].includes(says) ? says : 'link';
    // 글 칸이나 표시 칸이라고 스스로 말해도 진짜 칸이 아니면 단추로 본다: 칸은 이름을 덜 따진다
    return ['menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab', 'option', 'switch', 'treeitem'].includes(says) ? says : 'button';
  }

  function tell(el) {
    const r = role(el);
    const box = ['textbox', 'searchbox', 'spinbutton', 'slider', 'combobox', 'checkbox', 'radio'].includes(r);
    const type = (el.type || '').toString().toLowerCase();
    const window = near(up(el) || el, 'dialog[open],[role=dialog],[role=alertdialog],[aria-modal=true]');
    const name = box ? field(el) : named(el);
    return {
      role: r,
      name: name.slice(0, LONG),
      cut: name.length > LONG,
      href: el.tagName === 'A' && el.href ? String(el.href) : '',
      type: !['INPUT', 'BUTTON'].includes(el.tagName) ? '' : el.tagName === 'BUTTON' && type === 'submit' && !el.form ? 'button' : type === 'image' ? 'submit' : type,
      auto: (el.autocomplete || '').toString().toLowerCase(),
      in: window ? labelled(window) || (window.querySelector('h1,h2,h3') || {}).textContent?.trim().slice(0, 80) || '창' : '',
    };
  }

  const secret = (t) => ['password', 'file', 'hidden'].includes(t.type) || /password|^cc-|one-time-code/.test(t.auto);
  const showing = (el) => el.checkVisibility({ visibilityProperty: true, contentVisibilityAuto: true }) && el.getClientRects().length > 0;
  const shut = (el) => el.disabled === true || el.getAttribute('aria-disabled') === 'true' || !!near(el, '[inert]');

  function* every(root) {
    for (const el of root.querySelectorAll('*')) {
      yield el;
      const deep = inside(el);
      if (deep) yield* every(deep);
    }
  }

  function usable(el) {
    if (el.matches(NATIVE)) return !(el.tagName === 'INPUT' && ['hidden', 'file'].includes(el.type));
    if (edits(el) || ROLES.includes((el.getAttribute('role') || '').toLowerCase())) return true;
    if (el.tagName === 'LABEL' || near(el, 'a[href],button,summary,label')) return false;
    if (el.hasAttribute('onclick')) return true;
    if (getComputedStyle(el).cursor !== 'pointer') return false;
    return !up(el) || getComputedStyle(up(el)).cursor !== 'pointer';
  }

  // Enter 를 치면 브라우저가 대신 누르는 단추
  const sender = (el) => (el.tagName === 'INPUT' && el.form && [...el.getRootNode().querySelectorAll('button,input')].find((b) => b.form === el.form && ['submit', 'image'].includes(b.type))) || null;

  function refer(el) {
    let ref = own.ref.get(el);
    if (!ref) {
      ref = `ref_${(own.next += 1)}`;
      own.ref.set(el, ref);
    }
    own.of.set(ref, new WeakRef(el));
    return ref;
  }

  function read() {
    const items = [];
    const sends = new Set();
    let more = 0;
    for (const el of every(document)) {
      if (!(el instanceof HTMLElement) || !usable(el) || !showing(el)) continue;
      if (items.length >= MOST) {
        more += 1;
        continue;
      }
      const ref = refer(el);
      const t = tell(el);
      const send = ['textbox', 'searchbox'].includes(t.role) && sender(el);
      if (send) sends.add(send);
      const value = secret(t) ? '' : el.tagName === 'SELECT' ? (el.selectedOptions[0] || {}).label : t.role === 'textbox' && !('value' in el) ? seen(el) : ['checkbox', 'radio'].includes(t.role) ? '' : t.type && t.role === 'button' ? '' : el.value;
      const on = el.checked === true || ['true', 'page'].includes(el.getAttribute('aria-checked') || el.getAttribute('aria-selected') || el.getAttribute('aria-current') || '');
      const list = el.tagName === 'SELECT' ? [...el.options].slice(0, 40).map((o) => o.label.trim().slice(0, 60)) : [];
      items.push({ ref, ...t, value: String(value || '').slice(0, 200), on, off: shut(el), list, go: send ? refer(send) : '' });
    }
    const told = new Set(items.map((t) => t.ref));
    for (const el of sends) if (!told.has(refer(el))) items.push({ ref: refer(el), ...tell(el), unseen: true });
    return { items, more, frames: [...document.querySelectorAll('iframe')].filter(showing).length };
  }

  // 읽을 때 본 바로 그 요소이고, 그때와 이름과 하는 일이 같은가
  function same(el, saw = ask.saw) {
    const now = tell(el);
    return ['role', 'name', 'href', 'type', 'in'].every((k) => now[k] === saw[k]);
  }

  function find() {
    if (location.href !== ask.saw.url) return { no: 'moved' };
    const el = own.of.get(ask.ref)?.deref();
    if (!el || !el.isConnected) return { no: 'gone' };
    if (!same(el)) return { no: 'changed' };
    if (!showing(el)) return { no: 'hidden' };
    if (shut(el)) return { no: 'off' };
    return { el };
  }

  function click(el) {
    if (el.tagName === 'INPUT' && el.type === 'file') return { no: 'secret' };
    el.scrollIntoView({ block: 'center', behavior: 'instant' });
    const box = el.getBoundingClientRect();
    const at = { bubbles: true, cancelable: true, composed: true, view: window, clientX: box.x + box.width / 2, clientY: box.y + box.height / 2, button: 0 };
    const down = { ...at, buttons: 1, detail: 1, pointerId: 1, pointerType: 'mouse', isPrimary: true };
    el.dispatchEvent(new PointerEvent('pointerover', down));
    el.dispatchEvent(new PointerEvent('pointerdown', down));
    el.dispatchEvent(new MouseEvent('mousedown', down));
    el.focus?.({ preventScroll: true });
    // 누르기 시작하는 순간 다른 단추로 바뀌는 페이지가 있다
    if (!el.isConnected || !same(el)) return { no: 'changed' };
    el.dispatchEvent(new PointerEvent('pointerup', { ...down, buttons: 0 }));
    el.dispatchEvent(new MouseEvent('mouseup', { ...down, buttons: 0 }));
    if (!el.isConnected || !same(el)) return { no: 'changed' };
    const link = near(el, 'a[target]');
    const target = link?.target;
    if (link) link.target = '_self'; // 새 창은 Chrome 이 막는다
    el.click();
    if (link) link.target = target;
    return {};
  }

  const set = (el, key, v) => Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), key).set.call(el, v);
  const changed = (el) => ['input', 'change'].forEach((n) => el.dispatchEvent(new Event(n, { bubbles: true, composed: true })));

  function fill(el) {
    if (secret(tell(el))) return { no: 'secret' };
    const text = ask.text;
    if (el.tagName === 'SELECT') {
      const i = [...el.options].findIndex((o) => o.label.trim() === text.trim() || o.value === text);
      if (i < 0) return { no: 'option' };
      el.selectedIndex = i;
      changed(el);
      return { value: el.selectedOptions[0].label };
    }
    if (['checkbox', 'radio'].includes(el.type)) {
      if (el.checked !== /^(true|1|on|yes)$/i.test(text)) el.click();
      return { value: String(el.checked) };
    }
    el.scrollIntoView({ block: 'center', behavior: 'instant' });
    el.focus({ preventScroll: true });
    if (edits(el)) {
      getSelection().selectAllChildren(el);
      document.execCommand(text ? 'insertText' : 'delete', false, text);
      return { value: seen(el) };
    }
    if (el.readOnly || (el.tagName === 'INPUT' && !PLAIN.includes(el.type))) return { no: 'field' };
    set(el, 'value', text);
    changed(el);
    own.wrote.set(el, el.value);
    return { value: el.value };
  }

  function enter(el) {
    // 물어본 바로 그 단추를 누른다
    const send = sender(el);
    if (send ? own.of.get(ask.sends?.ref)?.deref() !== send || !same(send, ask.sends) : ask.sends) return { no: 'changed' };
    const key = { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true };
    el.focus({ preventScroll: true });
    const goes = el.dispatchEvent(new KeyboardEvent('keydown', key)) && el.dispatchEvent(new KeyboardEvent('keypress', key));
    if (goes && el.tagName === 'INPUT' && el.form && !send?.disabled) {
      if (send && !same(send, ask.sends)) return { no: 'changed' };
      el.form.requestSubmit(send);
    }
    el.dispatchEvent(new KeyboardEvent('keyup', key));
    return {};
  }

  function scroll() {
    const page = document.scrollingElement;
    const long = (e) => e.scrollHeight > e.clientHeight + 40 && /auto|scroll/.test(getComputedStyle(e).overflowY);
    const size = (e) => e.clientHeight * e.clientWidth;
    const box = page.scrollHeight > innerHeight + 40 ? page : [...every(document)].filter(long).sort((a, b) => size(b) - size(a))[0] || page;
    const step = (box === page ? innerHeight : box.clientHeight) * 0.8;
    box.scrollBy({ top: ask.up ? -step : step, behavior: 'instant' });
    return { left: Math.max(0, Math.round(box.scrollHeight - box.scrollTop - (box === page ? innerHeight : box.clientHeight))) };
  }

  function text() {
    let all = document.body?.innerText || '';
    for (const el of every(document)) {
      const deep = inside(el);
      if (deep && showing(el)) all += '\n' + [...deep.children].map((c) => c.innerText || '').join('\n');
    }
    all = all.replace(/\n{3,}/g, '\n\n');
    return { text: all.slice(ask.from, ask.from + ask.most), all: all.length, picked: ask.picked ? String(getSelection()).slice(0, ask.picked) : undefined };
  }

  // 확장이 주소를 본 뒤 다른 곳으로 넘어간 페이지
  if (location.origin !== ask.at) return { no: 'moved' };
  const touch = { click, fill, enter }[ask.do];
  let out;
  if (touch) {
    const got = find();
    out = got.el ? touch(got.el) : got;
  } else {
    out = { read, scroll, text }[ask.do]();
  }
  return { ...out, url: location.href, title: document.title };
}

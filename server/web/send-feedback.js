// One clock per visible conversation, shared by the pending and canonical nodes.
// A receipt is local UI only. It never posts, replays or alters a stored message.
const sendTok = (() => {
  const active = new WeakMap(), reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const ttl = 3600;
  const svg = path => {
    const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    icon.setAttribute('viewBox', '0 0 20 20');
    icon.setAttribute('aria-hidden', 'true');
    const stroke = document.createElementNS(icon.namespaceURI, 'path');
    stroke.setAttribute('d', path);
    icon.append(stroke);
    return icon;
  };
  const check = () => svg('M3.5 10.6l4.3 4.2L16.7 5');
  // 확인이 늦게 와도 보낼 때의 입력 방식과 작성칸 위치를 쓴다.
  function sourceBox(button) {
    if (!button?.getBoundingClientRect) return button;
    // 짧은 답을 붙이는 사이 보내기가 받아쓰기·멈추기로 바뀌면 같은 칸의 보이는 단추를 잰다.
    const next = button.nextElementSibling;
    const visible = next?.matches('.phone-go') && !button.getClientRects().length ? next : button;
    const rect = visible.getBoundingClientRect();
    return rect.width && rect.height ? {top:rect.top, input:byHand.input()} : null;
  }
  function arrival(pane, s, el) {
    const elapsed = performance.now() - s.start;
    if (reduce.matches || elapsed >= s.duration || !el.animate) return;
    const row = el.getBoundingClientRect(), view = pane.getBoundingClientRect();
    if (!row.width || !row.height || row.bottom <= view.top) return;
    // 말풍선이 대화창 밖으로 밀려 스크롤 길이가 늘지 않게 한다.
    const edge = Math.min(s.from.top, view.bottom, s.dock?.getBoundingClientRect().top ?? Infinity);
    const rise = Math.max(0, edge - row.bottom);
    const anim = el.animate([
      {transform:'translateY('+rise+'px)', opacity:0},
      {transform:'translateY(0px)', opacity:1}
    ], {duration:s.duration, easing:'cubic-bezier(.2,.8,.2,1)'});
    anim.currentTime = elapsed;
    return anim;
  }
  function cancel(pane, owner) {
    const s = active.get(pane);
    if (!s || owner && s.owner !== owner) return;
    active.delete(pane);
    clearTimeout(s.wake); clearTimeout(s.expire);
    cancelAnimationFrame(s.frame);
    s.stopVisit?.();
    s.anim?.cancel();
    s.observer?.disconnect();
    s.events.abort();
    s.notice?.remove();
    s.jump?.removeAttribute('data-sent-muted');
  }
  function refresh(pane) {
    const s = active.get(pane);
    if (!s) return;
    if (!pane.isConnected || !s.current()) return cancel(pane);
    const el = s.find();
    if (el !== s.el) {
      if (s.el) s.observer?.unobserve(s.el);
      if (el?.classList.contains('tk-me')) el.classList.remove('pop');
      s.el = el;
      if (el) {
        s.observer?.observe(el);
        if (s.anim?.playState === 'running' && s.anim.effect) s.anim.effect.target = el;
        else if (s.from) s.anim = arrival(pane,s,el);
      }
    }
    s.schedule();
  }
  function settleComposer(composer) {
    // 폴더 도구가 접히는 중이면 대화창 높이도 바뀐다. 높이만 먼저 확정한다.
    for(const a of composer?.getAnimations?.() || []) {
      if(a.transitionProperty==='grid-template-rows') a.finish();
    }
  }
  function begin(pane, owner, text, {find, current, jump, visit, dock, source, land}) {
    cancel(pane);
    if(!pane?.isConnected) return;
    const from=sourceBox(source);
    settleComposer(pane.closest('.pg')?.querySelector('.ft .comp') || source?.closest?.('#composer'));
    // 긴 대화에서는 새 줄이 아직 화면 아래에 있다. 도착할 자리에 먼저 맞춘 뒤 거리를 잰다.
    land?.(pane);
    const duration=!from || reduce.matches ? 0 : from.input==='key' ? 100 : from.input==='mouse' ? 250 : 300;
    const s = {owner, find, current, jump, visit, dock, from, duration, start:performance.now(),
      events:new AbortController(), excerpt:String(text || '').slice(0,240).trim().replace(/\s+/g,' ') || '첨부 파일'};
    active.set(pane, s);
    reduce.addEventListener('change', () => {
      if (reduce.matches) { s.duration=0; s.anim?.cancel() }
    }, {signal:s.events.signal});
    s.schedule = () => {
      if (s.frame || !s.ready || active.get(pane) !== s) return;
      s.frame = requestAnimationFrame(() => {
        s.frame = 0;
        if (active.get(pane) === s) draw(pane, s);
      });
    };
    refresh(pane);
  }
  // Memo and project-room replies are appended by their own renderers.
  // Bind to the new ordinal, so an identical earlier line cannot get the check.
  function appended(pane,source,selector,text,current,land,pending){
    if(!pane?.isConnected||!current())return;
    const list=pane.querySelectorAll(selector),index=list.length-1;
    if(index<0)return;
    const owner=pending||{},line=list[index].textContent.trim();
    const find=()=>{
      const row=pane.querySelectorAll(selector)[index];
      return row?.textContent.trim()===line ? row : null;
    };
    begin(pane,owner,text,{current,source,find,land});
    if(!pending)confirm(pane,owner);
  }
  // 작성칸이 닫히거나 대화가 갱신돼도 사용자가 누른 말에 도착한다.
  // 새로 손을 대거나 대화를 벗어나면 곧바로 이동을 멈춘다.
  function visitMessage(pane,s) {
    s.stopVisit?.();
    const input=new AbortController(),start=performance.now(),from=pane.scrollTop;
    s.goingBack=s.mode==='up';
    let frame;
    const stop=s.stopVisit=()=>{
      cancelAnimationFrame(frame);
      input.abort();
      s.stopVisit=null; s.goingBack=false;
    };
    for(const type of ['wheel','touchstart','pointerdown','keydown'])
      pane.addEventListener(type,stop,{passive:true,capture:true,signal:input.signal});
    const step=()=>{
      if(active.get(pane)!==s || !s.current() || !pane.isConnected) return stop();
      const el=s.find();
      if(!el?.isConnected) return stop();
      const rect=el.getBoundingClientRect(), box=pane.getBoundingClientRect();
      const v=window.visualViewport,a=Math.max(v?.offsetTop??0,box.top);
      const b=Math.min(v?v.height+v.offsetTop:innerHeight,box.bottom,s.dock?.getBoundingClientRect().top??Infinity);
      const y=rect.height>b-a-32 ? rect.bottom-b+16 : rect.top+rect.height/2-(a+b)/2;
      const t=reduce.matches?1:Math.min(1,(performance.now()-start)/320);
      const end=Math.max(0,Math.min(pane.scrollHeight-pane.clientHeight,pane.scrollTop+y));
      pane.scrollTop=from+(end-from)*(1-(1-t)**3);
      if(t<1) frame=requestAnimationFrame(step);
      else { stop(); s.schedule(); }
    };
    step();
  }
  function confirm(pane, owner) {
    const s = active.get(pane);
    if (!s || owner !== s.owner || s.confirmed) return;
    s.confirmed = true;
    // 아직 말풍선이 그려지지 않은 경우에도 화면을 영구히 붙들지 않는다.
    s.expire = setTimeout(() => cancel(pane, owner), ttl * 2);
    s.wake = setTimeout(() => {
      if (active.get(pane) !== s) return;
      s.ready = true;
      const opts = {passive:true, signal:s.events.signal};
      pane.addEventListener('scroll', s.schedule, opts);
      window.addEventListener('resize', s.schedule, opts);
      window.visualViewport?.addEventListener('resize', s.schedule, opts);
      window.visualViewport?.addEventListener('scroll', s.schedule, opts);
      document.addEventListener('visibilitychange', () => {
        if (document.hidden) cancel(pane, owner);
      }, opts);
      if (window.ResizeObserver) {
        s.observer = new ResizeObserver(s.schedule);
        for (const n of [pane, pane.firstElementChild, s.el, s.dock]) if (n) s.observer.observe(n);
      }
      refresh(pane);
    }, reduce.matches ? 0 : Math.max(0, s.duration - (performance.now() - s.start)));
  }
  function draw(pane, s) {
    if (!s.current() || !pane.isConnected) return cancel(pane);
    if(!s.el?.isConnected){
      const next=s.find();
      if(next){ s.el=next; s.observer?.observe(next) }
    }
    const el = s.el, box = pane.getBoundingClientRect(), v = window.visualViewport;
    const top = Math.max(box.top, v?.offsetTop ?? 0);
    const bottom = Math.min(box.bottom, v ? v.height+v.offsetTop : innerHeight,
      s.dock?.getBoundingClientRect().top || Infinity);
    if (!el?.isConnected || !box.width || bottom - top < 44 || !el.getClientRects().length) {
      s.notice?.remove(); s.notice = null;
      s.jump?.removeAttribute('data-sent-muted');
      return;
    }
    const r = el.getBoundingClientRect();
    const visible = r.height > 0 && r.bottom <= bottom+1 && r.bottom - Math.max(top,r.top) >= Math.min(32,r.height);
    const above = r.bottom < bottom;
    const mode = visible ? 'mark' : above ? 'up' : 'down';
    if (!s.notice || s.mode !== mode) {
      // 접수 시점이 아니라 처음 보인 시점부터 센다. 긴 답이 내 말을 밀어 내면
      // 이동 단추를 한 번은 누를 시간만큼 남긴다. 다시 스크롤해도 늘어나지 않는다.
      const now = performance.now();
      if (!s.until || (!visible && !s.findShown)) {
        s.until = Math.max(s.until || now + ttl, now + 1800);
        if (!visible) s.findShown = true;
        clearTimeout(s.expire);
        s.expire = setTimeout(() => cancel(pane, s.owner), s.until - now);
      }
      const keepFocus = s.notice && document.activeElement === s.notice;
      s.notice?.remove();
      const n = document.createElement(visible ? 'span' : 'button');
      s.mode = mode; s.notice = n;
      n.className = 'plop-sent ' + (visible ? 'sent-mark' : 'sent-find');
      n.append(check());
      if (visible) {
        n.setAttribute('role', 'status');
        const label = document.createElement('span');
        label.textContent = '보냈어요'; n.append(label);
      } else {
        n.type = 'button';
        n.setAttribute('aria-label', '보낸 메시지로 이동, ' + s.excerpt);
        const label = document.createElement('span');
        label.textContent = s.excerpt;
        n.append(label, svg(above ? 'M10 17V3m-6 6 6-6 6 6' : 'M10 3v14m-6-6 6 6 6-6'));
        n.onclick = () => {
          if (active.get(pane) !== s || !s.current()) return;
          const target = s.find();
          if (!target) return;
          s.visit?.();
          clearTimeout(s.expire);
          s.expire=setTimeout(()=>cancel(pane,s.owner),1800);
          visitMessage(pane,s);
          if (document.activeElement === n) {
            if (!target.hasAttribute('tabindex')) target.tabIndex = -1;
            target.focus({preventScroll:true});
          }
        };
      }
      s.jump?.setAttribute('data-sent-muted', '');
      document.body.append(n);
      if (keepFocus && !visible) n.focus({preventScroll:true});
    }
    const n = s.notice;
    n.style.left = (visible ? Math.min(box.right-11,r.right-3) : box.left+box.width/2)+'px';
    n.style.top = (visible ? Math.min(bottom-9,r.bottom-4) : bottom-29)+'px';
    n.style.maxWidth = Math.max(0,Math.min(330,box.width-36))+'px';
  }
  const accepted = r => !!r && !r.error && r.ok !== false && (Array.isArray(r.parts) || r.ok === true ||
    r.talk?.id != null || r.talk?.reply_id != null || r.route?.me_id != null || !!r.route?.to);
  const goingBack=pane=>!!active.get(pane)?.goingBack;
  return {begin, confirm, refresh, cancel, accepted, appended, sourceBox, settleComposer, goingBack};
})();

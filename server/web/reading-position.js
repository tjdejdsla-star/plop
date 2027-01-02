// Keep only row identifiers and geometry. Text, drafts, media and credentials stay out of storage.
function threadReading() {
  const marks = new Map();
  const storageKey = API === '' ? 'plop.reading.v1' : null;
  const valid = s => typeof s === 'string' && /^(talk|ask|step|result|moved)-\d+(-\d+)?$/.test(s);
  const news = s => /^result:\d+:\d+$/.test(s) ? s : '';
  let pending = 0, saveTimer, dirty = false, observer, scroller, restoreFrame, listeners;
  if (storageKey) {
    try {
      const saved = JSON.parse(sessionStorage.getItem(storageKey) || '[]');
      for (const [id,m] of saved.slice(-48)) {
        if (Number.isSafeInteger(id) && id>0 && valid(m.id) && Number.isFinite(m.y) && Number.isFinite(m.h))
          marks.set(id,{id:m.id,y:m.y,h:m.h,prev:valid(m.prev)?m.prev:null,next:valid(m.next)?m.next:null,half:news(m.half)});
      }
    } catch (_) {}
  }
  function flush() {
    if (!dirty || !storageKey) return;
    dirty = false;
    try { sessionStorage.setItem(storageKey, JSON.stringify([...marks])); } catch (_) {}
  }
  function remember(id, mark) {
    if (!Number.isSafeInteger(id) || id<=0 || (!mark && !marks.has(id))) return;
    marks.delete(id);
    if (mark) marks.set(id, mark);
    if (marks.size > 48) marks.delete(marks.keys().next().value);
    dirty = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(flush, 350);
  }
  const thread = () => S.cur?.v === 'th' && S.thD && !S.thIn ? +S.th?.id : 0;
  const usable = box => box === thV && box.isConnected && box.clientHeight && !box.closest('[data-gone]');
  function show(box) {
    const button = box.parentElement?.querySelector('.thread-latest');
    if (button) button.hidden = !S.thUp || !thread();
  }
  function capture(box, id) {
    if (!id || thread() !== id || !S.thUp || !usable(box)) return;
    const nodes = thLog.children, top = box.getBoundingClientRect().top;
    let lo = 0, hi = nodes.length;
    // Only probe a few visible rows, even for very long logs.
    while (lo < hi) {
      const i = (lo+hi) >> 1, rect = nodes[i].getBoundingClientRect();
      if (!rect.height) { hi = i; continue; }
      if (rect.bottom <= top+2) lo = i+1;
      else hi = i;
    }
    for (let i=lo; i<nodes.length; i++) {
      const node=nodes[i], key=node.dataset.read;
      if (!valid(key)) continue;
      const r=node.getBoundingClientRect();
      if (!r.height || r.bottom <= top+2) continue;
      if (r.top >= top+box.clientHeight) break;
      remember(id,{id:key, y:r.top-top, h:r.height, prev:nodes[i-1]?.dataset.read, next:nodes[i+1]?.dataset.read, half:thNews?.half});
      break;
    }
  }
  function moved(box) {
    if (!usable(box)) return;
    const top = box.scrollTop, id = thread();
    if (id) {
      if (nearBottom()) {
        S.thUp=false;
        remember(id,null);
      } else if (top < (S.thTop||0)-2) S.thUp=true;
      show(box);
      thSeen();
      if (S.thUp) {
        cancelAnimationFrame(pending);
        pending=requestAnimationFrame(()=>{ pending=0; capture(box,id); });
      }
    }
    S.thTop=top;
  }
  // 스크롤과 새 소식이 한 프레임에 겹치면 scroll 이벤트보다 먼저 화면을 다시 그릴 수 있다.
  // 이전 줄을 교체하기 전에 실제로 옮겨 간 곳을 저장하고, 끝으로 돌아왔으면 옛 자리를 비운다.
  function beforeRender() {
    const id=thread(), box=thV;
    if (!id || box!==scroller || !usable(box)) return;
    // 작업실의 대화는 shadow DOM 안의 슬롯에 있다. 사라진 패널의 위치는 저장하지 않는다.
    if (!box.contains(thLog) && !box.contains(thLog.parentElement?.assignedSlot || null)) return;
    const top=box.scrollTop;
    if (!pending && top===S.thTop) return;
    cancelAnimationFrame(pending);
    pending=0;
    if (nearBottom()) {
      S.thUp=false;
      remember(id,null);
    } else if (S.thUp || top < S.thTop-2) {
      S.thUp=true;
      capture(box,id);
    }
    S.thTop=top;
  }
  function restore(box = thV) {
    const id = thread(), m = marks.get(id);
    if (!id || !usable(box)) return false;
    // 보낸 말로 직접 이동하는 동안에는 직전 프레임의 읽기 위치를 다시 적용하지 않는다.
    if (sendTok.goingBack(box)) return true;
    if (!m) { show(box); return false; }
    const find = key => valid(key) && thLog.querySelector('[data-read="'+key+'"]');
    const row = find(m.id) || find(m.next) || find(m.prev);
    if (!row) {
      remember(id,null);
      S.thUp=false;
      show(box);
      return false;
    }
    const rect=row.getBoundingClientRect();
    if (!rect.height) return false;
    const y=row.dataset.read!==m.id?0:m.y<0 && m.h>0?m.y*rect.height/m.h:m.y;
    const top=box.getBoundingClientRect().top;
    const delta=rect.top-top-y;
    if (Math.abs(delta)>0.6) {
      let target=box.scrollTop+delta;
      // WebKit이 스크롤을 정수로 반올림해도 위쪽 2px 경계에서 읽던 줄이 바뀌지 않게 한다.
      const prev=row.previousElementSibling;
      if (row.dataset.read===m.id && y>=0 && prev && prev.dataset.read===m.prev) {
        const edge=prev.getBoundingClientRect().bottom-top-delta;
        if (edge<=2 && edge+target-Math.round(target)>2) target=Math.ceil(target);
      }
      box.scrollTop=target;
    }
    S.thTop=box.scrollTop;
    S.thUp=!nearBottom();
    if (!S.thUp) remember(id,null);
    show(box);
    return true;
  }
  // 다시 연 대화: 새 결과를 읽다 만 자리만 되찾는다. 다 본 대화는 맨 아래부터 보인다.
  function reopen() {
    const id=thread();
    const half=marks.get(id)?.half;
    if (half) { thNews?.resume(half); return restore(); }
    remember(id,null);
    return false;
  }
  // 여기에 세웠다. 맨 아래가 아니면 다시 그리거나 창이 바뀌어도 이 자리를 붙든다.
  function settle(top) {
    thV.scrollTop=top;
    S.thTop=thV.scrollTop;
    S.thUp=!nearBottom();
    thSeen();
    if (S.thUp) capture(thV,thread());
    else remember(thread(),null);
    show(thV);
  }
  // 아래에 아직 보지 않은 결과가 있으면 그 처음으로, 없으면 맨 아래로
  function latest() {
    const el=thNews?.first(thLog);
    if (el) { thNews.met(el.dataset.card); thLine?.draw(); settle(thEnd(el)); return; }
    remember(+S.th?.id,null);
    S.thUp=false;
    show(thV);
    thV.scrollTop=thV.scrollHeight;
    S.thTop=thV.scrollTop;
  }
  function mount(box) {
    if (scroller === box) return;
    scroller = box;
    observer?.disconnect();
    listeners?.abort();
    cancelAnimationFrame(restoreFrame);
    cancelAnimationFrame(pending);
    pending=0;
    if (!box) return;
    listeners = new AbortController();
    const options = {passive:true, signal:listeners.signal};
    box.addEventListener('scroll',()=>moved(box),options);
    box.addEventListener('wheel',e=>{
      if (box===thV && e.deltaY<0 && S.thD) { S.thUp=true; S.thIn=false; }
    },options);
    box.parentElement?.querySelector('.thread-latest')?.addEventListener('click',latest,options);
    if (window.ResizeObserver) {
      let height=box.clientHeight;
      observer = new ResizeObserver(()=>{
        // 일 799: 작성칸이 커지거나 자판이 올라와 상자가 줄면, 따라가던 대화는 맨 아래를 그대로 붙든다(마지막 말풍선이 가려지고 다음 답부터 안 따라오던 것).
        if (box.clientHeight!==height) {
          height=box.clientHeight;
          if (box===scroller && height && thread() && !S.thUp) { box.scrollTop=box.scrollHeight; S.thTop=box.scrollTop; }
        }
        cancelAnimationFrame(restoreFrame);
        restoreFrame=requestAnimationFrame(()=>{
          if (box===scroller && S.thUp && !restore(box)) show(box);
        });
      });
      observer.observe(box);
      observer.observe(thLog);
    }
  }
  window.addEventListener('pagehide',()=>{
    if (scroller && S.thUp) capture(scroller,thread());
    flush();
  });
  return {mount,beforeRender,restore,reopen,settle,latest,half:()=>marks.get(thread())?.half,forget:()=>remember(+S.th?.id,null)};
}

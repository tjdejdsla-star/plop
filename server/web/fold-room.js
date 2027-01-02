/* 대화에서 무언가를 접으면 내용이 짧아진다. 맨 끝에서는 화면이 따라 끌려 내려가 누른 줄이 밀리므로,
   누르는 순간 아래에 빈 칸을 두었다가 접힌 뒤에는 모자란 만큼만 남긴다.
   남긴 빈 칸은 손으로 올리거나 새 말이 채우는 만큼 걷히고, 다시 생기지 않는다.
   어느 화면이든 같게, 그 대화를 담은 굴리는 칸의 맨 끝에 둔다 */
const foldRoom=(()=>{
  const holds=new Map();   // 대화 칸 → 붙든 자리. 굴리는 칸은 화면을 다시 그리면 새로 생길 수 있다
  const scroller=n=>{ for(;n;n=n.assignedSlot||n.parentNode||n.host) if(n.nodeType===1&&/auto|scroll/.test(getComputedStyle(n).overflowY)) return n };
  function end(talk){
    const p=holds.get(talk); if(!p)return;
    holds.delete(talk); clearTimeout(p.timer); cancelAnimationFrame(p.frame); leave(p); p.size.disconnect(); p.pad.remove();
  }
  function leave(p){ p.words?.disconnect(); p.box?.removeEventListener('scroll',p.scrolled) }
  function enter(p,box){
    leave(p); p.box=box; box.append(p.pad);
    box.addEventListener('scroll',p.scrolled,{passive:true});
    p.size.observe(box);
    const watch={childList:true,subtree:true,characterData:true};
    p.words.observe(box,watch);
    // 휴대폰에서 slot으로 보이는 대화는 굴리는 칸의 자식이 아니다.
    // 같은 줄을 떼었다 붙이는 동안 0으로 돌아간 scrollTop을 손으로 올린 것으로 읽기 전에 복원한다.
    if(!box.contains(p.talk))p.words.observe(p.talk,watch);
  }
  /* 모자란 만큼만 남긴다. 다 채워졌으면 걷는다. put: 밀린 자리를 되돌린다(손으로 굴리는 중에는 하지 않는다) */
  function fit(talk,put=true){
    const p=holds.get(talk); if(!p)return;
    const box=talk.isConnected&&scroller(talk);
    if(!box)return end(talk);
    if(box!==p.box)enter(p,box);
    else if(box.lastChild!==p.pad)box.append(p.pad);   // 칸 속을 다시 그렸거나 새 말이 뒤에 붙었다
    if(p.wait||!box.clientHeight)return;
    // 상단 상태줄이 늦게 나타나면 굴리는 칸 자체가 내려간다. 보이는 줄의 화면 좌표를 유지한다.
    const top=box.getBoundingClientRect().top;
    if(put&&Math.abs(top-p.top)>.5){p.y=Math.max(0,p.y+top-p.top);p.top=top}
    const need=Math.ceil(p.y+box.clientHeight-(box.scrollHeight-p.pad.offsetHeight));
    if(need<=0)return end(talk);
    p.pad.style.height=need+'px';
    if(put&&Math.abs(box.scrollTop-p.y)>.5)box.scrollTop=p.y;
  }
  function hold(talk,box){
    let p=holds.get(talk);
    if(!p){
      p={talk,pad:document.createElement('div')};
      p.pad.setAttribute('aria-hidden','true'); p.pad.setAttribute('data-fold-room','');
      /* 끝이 짧아져 브라우저가 당긴 것은 손으로 올린 것이 아니다 */
      p.scrolled=()=>{ const b=p.box; if(b.scrollTop<p.y-.5&&b.scrollTop<b.scrollHeight-b.clientHeight-.5){ p.y=b.scrollTop; fit(talk,false) } };
      p.size=new ResizeObserver(()=>fit(talk));
      p.words=new MutationObserver(()=>fit(talk));
      holds.set(talk,p);
      p.size.observe(talk);
    }
    clearTimeout(p.timer); cancelAnimationFrame(p.frame);
    p.y=box.scrollTop; p.top=box.getBoundingClientRect().top; p.wait=true;
    p.pad.style.cssText='flex:none;height:'+(box.clientHeight+p.pad.offsetHeight)+'px';
    enter(p,box);
    const settle=()=>{ p.wait=false; fit(talk); p.box.dispatchEvent(new Event('foldroom')) };
    p.frame=requestAnimationFrame(()=>{
      const moving=talk.getAnimations?.({subtree:true}).some(a=>a.playState==='running'&&a.effect?.getComputedTiming().endTime<1000);
      if(moving)p.timer=setTimeout(settle,340); else settle();
    });
  }
  /* 문서에서 가장 먼저 듣는다: 카드가 누름을 받아 접기 전에 자리를 적어야 한다 */
  document.addEventListener('click',e=>{
    const t=e.composedPath()[0]?.closest?.('[aria-expanded="true"],summary');
    if(!t||t.matches('summary')&&!t.parentElement.open)return;
    const talk=t.closest('#messages,#beside-body,.th-log,#tkLog'), box=talk&&scroller(talk);
    if(box&&box.scrollTop>0)hold(talk,box);
  },true);
  return {
    drop:end,   // 다른 대화를 열 때
    folding:box=>[...holds.values()].some(p=>p.box===box&&p.wait),
  };
})();

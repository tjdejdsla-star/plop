// Keep the search field mounted during remote updates. Only row ids and
// offsets are needed to keep a conversation in place across pane changes.
const wbView=(()=>{
  let desk, box, mark, observer, opening, selected, lastFilter, lastParts, lastControls, lastRows;
  const find=id=>id && box.querySelector('.wb-open[data-id="'+Number(id)+'"]');
  const target=()=>S.stack.find(d=>d.t==='thread')?.id;
  function capture(prefer){
    if(!box?.isConnected||!box.clientHeight||!box.clientWidth)return;
    if(box.scrollTop<=1&&!prefer){mark=null;return}
    const frame=box.getBoundingClientRect(), rows=box.children;
    let item=find(prefer||SR.activeElement?.dataset?.id||target());
    const rect=item?.getBoundingClientRect();
    if(!rect||rect.top<frame.top-1||rect.bottom>frame.bottom+1){
      if(box.scrollTop<=1){mark=null;return}
      // Find the first partially visible row without scanning the whole list.
      let lo=0, hi=rows.length;
      while(lo<hi){
        const mid=(lo+hi)>>1;
        if(rows[mid].getBoundingClientRect().bottom<=frame.top)lo=mid+1;
        else hi=mid;
      }
      // A group title has no conversation: take the row after it.
      for(item=null;!item&&rows[lo];lo++)item=rows[lo].querySelector('.wb-open');
    }
    if(!item)return;
    const row=item.parentElement;
    const ids=[row,row.nextElementSibling,row.previousElementSibling].map(r=>r?.querySelector('.wb-open')?.dataset.id);
    mark={ids,y:item.getBoundingClientRect().top,edge:frame.top};
  }
  function restore(){
    if(!mark||!box?.clientHeight||!box.clientWidth)return;
    const item=mark.ids.map(find).find(Boolean);
    if(!item){box.scrollTop=0;return}
    const frame=box.getBoundingClientRect(), rect=item.getBoundingClientRect();
    const top=clamp(Math.min(0,mark.y-mark.edge),mark.y-frame.top,Math.max(0,frame.height-rect.height));
    const delta=rect.top-frame.top-top;
    if(Math.abs(delta)>.5)box.scrollTop+=delta;
  }
  function detach(){
    observer?.disconnect();
    wbCloseSlide();
    if(box)box.onscroll=null;
    desk=box=lastParts=lastControls=lastRows=null;
  }
  function paint(){
    const live=S.page==='workbench'&&$('#mn .pane:not([data-gone]) .work-desk');
    if(!live){
      if(desk)detach();
      if(S.page!=='workbench'){
        opening=null;
        // A shortcut should not clear a search in the regular workbench.
        if(WB.beforeRunning){
          if(WB.filter==='run'&&!WB.query){
            Object.assign(WB,WB.beforeRunning);
            if(WB.query)DRAFT.wbQuery=WB.query;
          }
          delete WB.beforeRunning;
        }
      }
      return;
    }
    const mounted=live!==desk;
    if(mounted){
      detach();
      desk=live;
      box=$('.work-scroll',desk);
      box.onscroll=()=>{wbCloseSlide();capture()};
      box.onpointerdown=box.oncontextmenu=wbHold;
      observer??=new ResizeObserver(restore);
      observer.observe(box);
    }
    const input=$('[data-in=wbQuery]',desk);
    if(input.value!==WB.query)input.value=WB.query;
    wbFindSync(desk);
    const filter=JSON.stringify([WB.query,WB.filter,WB.sort,WB.direction,WB.project]);
    const reset=filter!==lastFilter;
    if(reset){mark=null;lastFilter=filter}
    const parts=[WB.items,WB.failed,filter,Array.from(WB.pins).join(','),new Date().toDateString(),Array.from(WB.folded||[]).join('|'),D.done];
    const changed=mounted||parts.some((x,i)=>lastParts[i]!==x);
    if(changed){
      const active=SR.activeElement, btn=desk.contains(active)&&active?.dataset;
      const {controls,rows}=wbRows();
      if(!mounted&&!reset&&lastParts[0]!==WB.items)capture();
      if(controls!==lastControls)$('#wb-tools',desk).innerHTML=controls;
      if(rows!==lastRows){wbCloseSlide();box.innerHTML=rows;pjLoadShots(box)}
      lastControls=controls;lastRows=rows;lastParts=parts;
      if(reset)box.scrollTop=0;
      if(btn?.act&&!active.isConnected&&!SR.activeElement){
        const same=$$('[data-act]',desk).find(b=>b.dataset.act===btn.act&&b.dataset.id===btn.id&&b.dataset.v===btn.v&&!b.disabled&&b.offsetWidth);
        (same||input).focus({preventScroll:true});
      }
    }
    const next=target();
    if(changed||next!==selected){
      const active=find(next);
      $$('.wb-row.active',box).forEach(row=>{
        row.classList.remove('active');
        $('.wb-open',row).setAttribute('aria-current','false');
      });
      if(active){
        active.setAttribute('aria-current','true');
        active.parentElement.classList.add('active');
      }
      const reveal=active&&next!==selected&&!mark;
      selected=next;
      restore();
      if(reveal){
        const r=active.getBoundingClientRect(), b=box.getBoundingClientRect();
        if(r.top<b.top||r.bottom>b.bottom)box.scrollTop+=r.top-b.top-(b.height-r.height)/2;
      }
    }
    if(opening&&!S.stack.length){
      if(opening.keys){
        const back=find(opening.id)||mark?.ids.map(find).find(Boolean)||$('.wb-open',box);
        (back||input).focus({preventScroll:true});
      }
      opening=null;
    }
  }
  return {
    paint,
    open(id,keys){capture(id);opening={id,keys}},
    search(field){if(field.closest('.work-desk')!==desk)return; wbRoute.cancel();WB.query=field.value;paint()},
    leaving(){if(desk&&!mark)capture(opening?.id)},
  };
})();

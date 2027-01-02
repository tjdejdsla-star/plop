/* 답을 내용에 맞는 모양으로 (richtalk-1225, 서버 richtalk.py 의 글 덩이). 서버가 고른 모양(look)대로 그린다. 받은 것은 모두 글로만 넣는다. */
function richBlocks(t){ const b=t&&!t.lead&&t.done!==false&&Array.isArray(t.blocks)?t.blocks:[]; return b.length?b:null }
/* 아직 쓰는 중이라 덩이가 없는 답: 굵은 글씨, 링크, 표가 든 글이 있으면 그것을(text 는 표시를 뗀 글) */
function richText(t){ return t.lead?plopT(t.lead.say)+'\n\n'+(t.lead.body||''):t.rich||t.text||'' }   // lead: 본체가 나눠 준 안내 줄. 첫 문단(어느 스레드인지)은 has-lead 가 흐리게 놓는다
/* 놓은 답에 글 꼴을 입히고 딸린 파일을 붙인다. 내 말풍선에는 붙여 보낸 사진과 영상을. 어느 화면의 말풍선이나 이 한 벌이다 */
const tkEsc=s=>String(s).replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
const richData=v=>v?tkEsc(JSON.stringify(v)):'';
function richDress(root){
  for(const el of root.querySelectorAll('.answer,.with-answer,.sent-with')){
    if(el._rich!=null) continue;
    el._rich=el.dataset.rich||el.dataset.k||'';
    const plain=el.textContent;
    try{
      if(el.matches('.sent-with')) el.append(tkStrip(JSON.parse(el._rich)));
      else if(el.matches('.with-answer')){ const box=mediaListEl(JSON.parse(el._rich),{compact:true}); if(box) el.append(box) }
      else if(el._rich) richInto(el,JSON.parse(el._rich));
      else mdInto(el,plain);
    }catch{ el.textContent=plain }
  }
}
/* 카드에 이미 나온 사진은 답 아래에 되풀이하지 않는다 */
function richRest(media,blocks){ return blocks?(media||[]).filter(m=>m.in!=='cards'):media||[] }
function richInto(box,blocks){
  const set=pvSet(blocks.concat(JSON.parse(box.dataset.rest||'[]')));   // 크게 본 화면에서 옆으로 넘길 줄. 접혀 아직 그리지 않은 것까지
  box.textContent=''; box.classList.add('md','rt');
  for(const b of blocks){
    if(b.t==='cards') box.append(...rtCards(b,set));
    else if(b.graph) box.append(grChart(b.graph,b.rows));
    else if(glance.knows(b.glance)) box.append(glance.make(b.glance));
    else if(b.versus) box.append(rtVersus(b,set));
    else if(b.stat) box.append(rtStat(b.stat));
    else if(b.t==='pics') box.append(rtPics(b,set));
    else if(rtWords(b)) box.append(rtPaper(b));
    else{
      const solo=b.link||b.video&&b.video.solo;
      if(!solo){ const one=h('div'); blocksInto(one,[b]); one.querySelectorAll('.md-tw').forEach(rtSwipe); box.append(...one.children) }
      if(b.link) box.append(rtLink(b.link));
      if(b.video) box.append(rtVideo(b.video));
    }
  }
  return box;
}
const RT_NS='http://www.w3.org/2000/svg';
function rtSvg(tag,at,text){ const n=document.createElementNS(RT_NS,tag); for(const k in at) n.setAttribute(k,at[k]); if(text!=null) n.textContent=text; return n }
function rtIcon(d,size){ const s=rtSvg('svg',{width:size,height:size,viewBox:'0 0 16 16',fill:'none',stroke:'currentColor','stroke-width':1.6,'stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true'}); s.append(rtSvg('path',{d})); return s }
const rtWeb=u=>/^https?:\/\//.test(String(u||''))?String(u):'';
function rtOut(cls,url){ const a=h('a',cls); a.href=url; a.target='_blank'; a.rel='noopener noreferrer'; a.addEventListener('pointerdown',mediaStop); a.onclick=function(e){ e.stopPropagation(); if(native('open',{url:this.href})) e.preventDefault() }; return a }
function rtPic(url,name,no,gone){
  const f=h('span','rt-ph'), im=h('img'); im.alt=''; im.decoding='async';
  im.onload=()=>{ f.classList.add('on'); mirSoon(400) };
  im.onerror=()=>{ f.remove(); if(gone) gone() };
  im.src=mediaSrc(url); f.append(im); if(no) f.append(h('span','rt-no',String(no))); return f;
}
function rtOpen(x,set){
  if(x.photo) viewOpen({...pvOne(x),set});
  else{ const u=rtWeb(x.map)||rtWeb(x.url); if(u&&!native('open',{url:u})) window.open(u,'_blank','noopener') }
}
/* 크게 보는 창의 아래: 이름, 까닭, 주소와 전화, 갈 곳 */
function rtAbout(x){
  const box=h('div','rt-ab'), go=h('div','rt-go');
  box.append(h('b',null,x.name));
  if(x.say) box.append(h('p',null,x.say));
  const where=[x.addr,x.tel].filter(Boolean).join(' · ');
  if(where) box.append(h('p','rt-ad',where));
  for(const [say,url] of [['지도',x.map],['자세히',x.url],['사진 출처',x.src]]) if(rtWeb(url)){ const a=rtOut(url===x.src?'':'main',rtWeb(url)); a.textContent=say; go.append(a) }
  if(go.children.length) box.append(go);
  return box;
}
function rtCards(b,set){
  const look=b.look||'list', box=h('div','rt-'+look), rows=b.items||[], first=rows[0]||{};
  const rail=look==='flip'?h('div','rt-rail'):box;
  if(look==='big'){ if(rows.length===1&&first.photo&&first.ratio<.85) box.classList.add('side'); else if(rows.length%2) box.classList.add('lead') }
  if(look==='poster') box.dataset.n=Math.min(3,rows.length);
  if(look==='list'&&b.kind==='thing'&&rows.some(x=>x.ratio<.85)) box.classList.add('tall');
  rows.forEach((x,i)=>{
    const press=x.photo||rtWeb(x.map)||rtWeb(x.url), it=h(press?'button':'div','rt-it'), tx=h('span','rt-tx');
    if(press){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x,set) } }
    if(look==='plan') it.append(h('span','rt-when',x.when||''),h('i','rt-dot'));
    if(x.photo){
      const f=rtPic(x.photo,x.name,look==='plan'?0:x.no,()=>it.classList.add('bare'));
      if(look==='flip') f.style.aspectRatio=Math.max(.66,Math.min(1.6,x.ratio||1.4));
      if(look==='big'&&!i&&box.classList.contains('lead')) f.style.aspectRatio=Math.max(1.2,Math.min(1.78,x.ratio||1.6));
      if(look==='plan') it.classList.add('pic');
      it.append(f);
    } else it.classList.add('bare');
    tx.append(h('span','rt-nm',(x.no&&(!x.photo||look==='plan')?x.no+'. ':'')+x.name));
    if(x.say) tx.append(h('span','rt-sy',x.say));
    it.append(tx); rail.append(it);
  });
  const out=[box];
  if(look==='flip'){
    rail.tabIndex=0; rail.setAttribute('aria-label','옆으로 넘겨 보기'); rail.addEventListener('pointerdown',mediaStop); box.append(rail);
    const dots=h('div','rt-dots'); rows.forEach((_,i)=>dots.append(h('i',i?'':'on')));
    if(rows.length>1) box.append(dots);
    rail.addEventListener('scroll',()=>{ const k=Math.round(rail.scrollLeft/Math.max(1,rail.scrollWidth-rail.clientWidth)*(rows.length-1)); [...dots.children].forEach((d,i)=>d.classList.toggle('on',i===k)); mirSoon(200) },{passive:true});
  }
  if(b.map) out.push(rtMap(b.map,rows));
  return out;
}
function rtMap(m,rows){
  const box=h('div','rt-map');
  for(const k of ['light','dark']){ const im=h('img',k); im.alt=k==='light'?m.pins.map(p=>p.name).join(', ')+' 지도':''; im.decoding='async'; im.onload=()=>mirSoon(400); im.onerror=()=>box.remove(); im.src=mediaSrc(m[k]); box.append(im) }
  for(const p of m.pins){
    const x=rows.find(r=>r.name===p.name)||p, a=rtOut('rt-pin',rtWeb(x.map)||'https://map.kakao.com/link/map/'+p.lat+','+p.lon);
    a.textContent=m.pins.length>1?p.no:''; a.setAttribute('aria-label',p.name+' 지도에서 보기'); a.style.left=p.x*100+'%'; a.style.top=p.y*100+'%'; box.append(a);
  }
  return box;
}
function rtVersus(b,set){
  const box=h('div','rt-vs'), k=b.versus.length, head=h('div','rt-vr'), pics=b.versus.some(x=>x.photo); box.style.setProperty('--k',k);
  for(const x of b.versus){
    const it=h(x.photo?'button':'div','rt-it'); if(x.photo){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x,set) }; it.append(rtPic(x.photo,x.name)) } else if(pics) it.append(h('span','rt-ph'));
    it.append(h('span','rt-nm',x.name)); head.append(it);
  }
  box.append(head);
  for(const r of b.rows.slice(1)){ box.append(h('div','rt-vk',r[0])); const row=h('div','rt-vr'); r.slice(1,k+1).forEach(v=>row.append(h('span',null,v||'-'))); box.append(row) }
  return box;
}
/* 만든 그림과 화면. 놓는 모양(look)은 서버가 수와 설명을 보고 정하고(saying.py), 크기는 그림의 비율대로 여기서 맞춘다 */
// 같은 결과의 표지와 부록은 한 자리를 쓴다. 전체 화면에서는 원본을 모두 넘겨 볼 수 있다.
const rtPaneNames={try:'테스트 화면',page:'웹페이지',compare:'전후 사진',photos:'사진',video:'영상',
  'more-video':'영상','more-photos':'원본 사진'};
// 전후 한 벌을 쪼개거나 이름이 다른 두 장을 임의로 연결하지 않는다.
function rtComparisons(items){
  if(!items||items.length<4||items.length%2)return [];
  const result=[];
  for(let i=0;i<items.length;i+=2){
    const a=items[i],b=items[i+1];
    if(a.kind!=='image'||b.kind!=='image'||a.word!=='전'||b.word!=='후'||
      a.name!==b.name||!a.url||!b.url||a.url===b.url)return [];
    result.push({name:String(a.name||'').trim()||'비교 '+(result.length+1),items:[a,b]});
  }
  return result;
}
const rtLastComparison=new Map();
function rtComparisonBar(pairs,pick){
  const bar=h('div','rt-pairbar'),title=h('button','rt-pairname'),name=h('span');
  const list=h('dialog','rt-actions rt-pairlist'),position=h('span','rt-count');
  const prev=h('button','rt-pairarrow'),next=h('button','rt-pairarrow');
  for(const button of [title,prev,next])button.type='button';
  prev.append(rtIcon('M10 2.75 4.75 8 10 13.25',15));prev.setAttribute('aria-label','이전 비교');
  next.append(rtIcon('M6 2.75 11.25 8 6 13.25',15));next.setAttribute('aria-label','다음 비교');
  title.append(name,rtIcon('M3 6 8 11 13 6',14));title.setAttribute('aria-haspopup','dialog');
  title.setAttribute('aria-expanded','false');list.setAttribute('aria-label','비교할 화면 선택');
  position.setAttribute('aria-live','polite');bar.append(title,prev,position,next,list);
  bar.addEventListener('pointerdown',mediaStop);bar.addEventListener('click',mediaStop);
  let at=0;
  prev.onclick=()=>{if(at>0)pick(at-1)};
  next.onclick=()=>{if(at+1<pairs.length)pick(at+1)};
  const rows=pairs.map((pair,i)=>{
    const row=h('button','rt-action');row.type='button';
    row.append(h('span',null,pair.name),rtIcon('M2.5 8 6 11.5 13.5 4',16));
    row.onclick=()=>{list.close();if(i!==at)pick(i)};
    list.append(row);return row;
  });
  title.onclick=()=>{
    title.setAttribute('aria-expanded','true');list.showModal();
    const rect=title.getBoundingClientRect(),w=list.offsetWidth,ht=list.offsetHeight;
    list.style.left=Math.max(8,Math.min(innerWidth-w-8,rect.left))+'px';
    list.style.top=Math.max(8,Math.min(innerHeight-ht-8,rect.bottom+ht+12<=innerHeight?rect.bottom+3:rect.top-ht-3))+'px';
    rows[at].focus({preventScroll:true});rows[at].scrollIntoView({block:'nearest'});
  };
  list.onclose=()=>{title.setAttribute('aria-expanded','false');title.focus({preventScroll:true})};
  list.onclick=e=>{if(e.target===list)list.close()};
  list.onkeydown=e=>{
    e.stopPropagation();
    const i=rows.indexOf(document.activeElement);
    if(e.key==='Escape'){e.preventDefault();list.close();return}
    if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();rows[(i+(e.key==='ArrowUp'?-1:1)+rows.length)%rows.length].focus()}
  };
  function update(i){
    at=i;
    name.textContent=pairs[at].name;title.title=name.textContent;
    prev.disabled=at===0; next.disabled=at===pairs.length-1;
    rows.forEach((b,k)=>b.setAttribute('aria-pressed',String(k===at)));
    position.textContent=(at+1)+' / '+pairs.length;
  }
  return {bar,update};
}

const rtLastPane=new Map();
function rtGallery(items,set){
  const groups=new Map(), key=JSON.stringify(items.map(x=>[x.pane,x.url]));
  for(const x of items){
    const id=Object.hasOwn(rtPaneNames,x.pane)?x.pane:'photos';
    if(!groups.has(id))groups.set(id,[]);
    groups.get(id).push(x);
  }
  const ids=[...groups.keys()], main=ids.filter(id=>!id.startsWith('more-')), extra=ids.filter(id=>id.startsWith('more-'));
  const pairs=rtComparisons(groups.get('compare'));
  if(!main.length||ids.length<2&&!pairs.length)return rtPics({look:items.length===1?'one':'row',items},set);
  const wrap=h('div','rt-gallery'), nav=h('div','rt-nav'), panel=h('div','rt-pane');
  const tabs=h('div','rt-tabs'), buttons=new Map();
  let activeItems=[];
  wrap.append(nav,panel);nav.append(tabs);
  nav.setAttribute('role','group');nav.setAttribute('aria-label','결과물');
  panel.setAttribute('aria-live','polite');
  nav.addEventListener('pointerdown',mediaStop);nav.addEventListener('click',mediaStop);
  let pairIndex=rtLastComparison.get(key)??0;
  if(!pairs[pairIndex])pairIndex=0;
  const chooser=pairs.length?rtComparisonBar(pairs,i=>{
    pairIndex=i;
    rtLastComparison.set(key,i);
    if(rtLastComparison.size>64)rtLastComparison.delete(rtLastComparison.keys().next().value);
    show('compare',true);
  }):null;
  if(chooser){
    if(ids.length===1){nav.classList.add('rt-onlypairs');nav.append(chooser.bar)}
    else panel.before(chooser.bar);
  }
  function show(id,remember){
    const pairView=id==='compare'&&chooser;
    const images=pairView?pairs[pairIndex].items:groups.get(id);
    // 짧은 묶음으로 바꿔도 탭과 다음 글은 제자리에 둔다. 여유 공간은 대화 끝에만 생긴다.
    if(remember&&wrap.isConnected){
      const list=wrap.closest('#messages'), log=list?.closest('#log');
      const thread=wrap.closest('.wd-host.wd-th'), area=thread?.assignedSlot?.closest('.th-bd');
      if(log)list.style.setProperty('--rt-offset',log.scrollTop+'px');
      if(area){
        // 별도 스크롤 영역에 끼워 넣은 스레드에서는 아래쪽에 이미 남은 공간을 뺀다.
        const gap=Math.max(0,area.scrollHeight-area.clientHeight-area.scrollTop);
        const keep=area.scrollTop>0?Math.max(0,thread.offsetHeight-gap):0;
        thread.style.setProperty('--rt-thread-height',keep+'px');
      }
      if(log||area)wrap.dataset.reading='';
    }
    if(chooser){chooser.bar.hidden=!pairView;if(pairView)chooser.update(pairIndex)}
    const previous=tabs.querySelector('[aria-pressed=true]');
    const from=previous&&{left:previous.offsetLeft,width:previous.offsetWidth};
    const pair=images.length===2&&images[0].word==='전'&&images[1].word==='후';
    const look=images.length===1?'one':pair?'pair':images.length<4?'row':'wall';
    for(const [name,btn] of buttons){
      btn.setAttribute('aria-pressed',String(id===name));
    }
    const active=buttons.get(id);
    if(from&&from.width&&active.offsetWidth){
      active.style.setProperty('--rt-shift',(from.left-active.offsetLeft)+'px');
      active.style.setProperty('--rt-length',from.width/active.offsetWidth);
    }
    if(active.offsetLeft<tabs.scrollLeft)tabs.scrollLeft=active.offsetLeft;
    if(active.offsetLeft+active.offsetWidth>tabs.scrollLeft+tabs.clientWidth)tabs.scrollLeft=active.offsetLeft+active.offsetWidth-tabs.clientWidth;
    activeItems=images;
    const view=rtPics({items:images,look},set);
    if(pairView&&images.every(x=>x.ratio>0&&x.ratio<.85)){
      view.classList.add('rt-portrait');
      view.style.setProperty('--pair-aspect',Math.max(.46,...images.map(x=>x.ratio)));
    }
    panel.replaceChildren(view);
    if(remember){
      rtLastPane.set(key,id);
      if(rtLastPane.size>64)rtLastPane.delete(rtLastPane.keys().next().value);
    }
  }
  for(const id of [...main,...extra]){
    const btn=h('button','rt-tab',rtPaneNames[id]);btn.type='button';
    btn.onclick=()=>{if(btn.getAttribute('aria-pressed')!=='true')show(id,true)};
    buttons.set(id,btn);tabs.append(btn);
  }
  rtGalleryActions(nav,panel,()=>activeItems);
  const last=rtLastPane.get(key);
  show(groups.has(last)?last:main[0],false);
  return wrap;
}
// 탭은 자료를 바꾸고, 오른쪽 메뉴는 눈앞의 원본만 저장하거나 시스템 공유 창으로 보낸다.
function rtGalleryActions(nav,panel,active){
  const more=h('button','rt-switch'), dots=h('span',null,'···'), menu=h('dialog','rt-actions');
  more.type='button';dots.setAttribute('aria-hidden','true');more.append(dots);
  more.setAttribute('aria-label','저장 및 공유');more.setAttribute('aria-haspopup','dialog');
  more.setAttribute('aria-expanded','false');menu.setAttribute('aria-label','저장 및 공유');
  nav.append(more,menu);
  function targets(){
    const items=active(),rail=panel.querySelector('.rt-pics');
    if(items.length<2||!rail||rail.scrollWidth<=rail.clientWidth+1)return items;
    const box=rail.getBoundingClientRect(),mid=box.left+box.width/2;
    let index=0,best=Infinity;
    [...rail.children].forEach((node,i)=>{
      const r=node.getBoundingClientRect(),dist=Math.abs(r.left+r.width/2-mid);
      if(dist<best){best=dist;index=i}
    });
    return [items[index]];
  }
  function place(){
    const rect=more.getBoundingClientRect(),w=menu.offsetWidth,h=menu.offsetHeight;
    menu.style.left=Math.max(8,Math.min(innerWidth-w-8,rect.right-w))+'px';
    menu.style.top=Math.max(8,rect.bottom+h+12<=innerHeight?rect.bottom+4:rect.top-h-4)+'px';
  }
  function row(title,path,run){
    const b=h('button','rt-action');b.type='button';
    b.append(h('span',null,title),rtIcon(path,17));
    b.onclick=e=>{e.stopPropagation();run(b)};menu.append(b);
  }
  function show(){
    menu.replaceChildren();
    const files=targets();
    const action=(share,title,icon)=>row(title,icon,()=>{
      if(files.length===1){give(files[0],share);return}
      menu.replaceChildren();
      files.forEach((x,i)=>row(x.word||x.name||String(i+1),icon,()=>give(x,share)));
      place();menu.querySelector('button')?.focus({preventScroll:true});
    });
    action(false,'저장','M8 2v8m-3-3 3 3 3-3M2 11v2a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1v-2');
    if(!vwApp()&&navigator.share&&navigator.canShare&&files.some(canShare)){
      action(true,'공유','M8 10V1m-3 3 3-3 3 3M5 6H3a1 1 0 0 0-1 1v7a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7a1 1 0 0 0-1-1h-2');
    }
    menu.showModal();more.setAttribute('aria-expanded','true');place();
  }
  function canShare(x){
    const type=({page:'text/html',video:'video/mp4',image:'image/png'})[x.kind];
    try{return navigator.canShare({files:[new File([''],fileName(x,type),{type})]})}catch{return false}
  }
  function fileName(x,type){
    const ext=({'image/png':'png','image/jpeg':'jpg','image/webp':'webp','image/gif':'gif','image/avif':'avif','video/quicktime':'mov','video/webm':'webm','video/mp4':'mp4','text/html':'html'})[type.split(';')[0]]||({page:'html',video:'mp4',image:'jpg'})[x.kind];
    const name=vwName({name:x.word||x.name||'plop'}).replace(/\.(?:jpeg|jpg|webp|gif|png|avif|mp4|webm|mov|html?)$/i,'');
    return (name||'plop')+'.'+ext;
  }
  async function give(x,share){
    if(more.disabled)return;
    menu.close();
    if(!live){toast('예시 화면이라 저장하지 않아요');return}
    const src=mediaSrc(x.url);
    if(!/^\/[^/\\]/.test(x.url)||!vwPath(src)){toast('파일을 받지 못했어요. 다시 눌러 주세요');return}
    if(vwApp()&&vwAppFiles()){native('file',{path:x.url,name:fileName(x,''),kind:pvOne(x).kind});return}
    more.disabled=true;
    try{
      const res=await fetch(src,{redirect:'error'});
      if(!res.ok)throw Error();
      const data=await res.blob(),name=fileName(x,data.type);
      if(!nav.isConnected||!targets().includes(x))return;
      if(!share){vwDown(data,name);return}
      const payload={files:[new File([data],name,{type:data.type})]};
      if(!navigator.canShare(payload))throw Error();
      await navigator.share(payload);
    }catch(e){if(e.name!=='AbortError')toast(share?'공유하지 못했어요':'저장하지 못했어요')}
    finally{more.disabled=false}
  }
  more.onclick=e=>{e.stopPropagation();show()};
  menu.onclick=e=>{if(e.target===menu)menu.close()};
  menu.onkeydown=e=>{
    e.stopPropagation();
    if(e.key==='Escape'){e.preventDefault();menu.close();return}
    if(e.key==='ArrowUp'||e.key==='ArrowDown'){
      e.preventDefault();
      const buttons=[...menu.querySelectorAll('button')],dir=e.key==='ArrowDown'?1:-1;
      buttons[(buttons.indexOf(e.target)+dir+buttons.length)%buttons.length]?.focus();
    }
  };
  menu.onclose=()=>{more.setAttribute('aria-expanded','false');more.focus({preventScroll:true})};
}
function rtPics(b,set){
  if(b.look==='gallery')return rtGallery(b.items||[],set);
  const all=b.items||[], n=all.length, most=b.look==='wall'&&n>8?8:n, named=n>1&&new Set(all.map(x=>x.word||x.name)).size===n;
  const box=h('div','rt-pics as-'+b.look+(all.reduce((s,x)=>s+(x.ratio||1),0)/n>(b.look==='wall'?1.55:1.2)?' wide':'')+(named&&all.some(x=>x.say)?' told':'')+(all.some(x=>x.ratio<.8)&&all.some(x=>x.ratio>1.2)?' mix':''));
  box.style.setProperty('--n',most);
  const fit=(el,r)=>{ el.style.setProperty('--r',Math.max(.46,Math.min(3,r))) };   // 아주 긴 화면은 윗부분만
  all.slice(0,most).forEach((x,i)=>{
    const it=h('button','rt-it'+(x.ratio>1.2?' broad':'')), rule=mediaCommand(x);
    const movie=x.kind==='video';
    const name=x.word||x.name||(rule.page?'웹페이지':movie?'영상':'그림'), thumb=x.thumb||(rule.page||movie?null:x.url);
    fit(it,rule.page?1.78:x.ratio||1);
    it.type='button';
    it.setAttribute('aria-label',[x.word||x.name||'',rule.page||rule.doc?rule.text:x.kind==='video'?'틀기':'크게 보기'].filter(Boolean).join(' ').trim());
    it.addEventListener('pointerdown',mediaStop);
    it.onclick=e=>{ e.stopPropagation();viewOpen({...pvOne(x),set,job:+it.closest('[data-card]')?.dataset.card.split(':')[1]||0}) };
    if(rule.page){it.classList.add('rt-page');it.dataset.previewSrc=x.url||''}
    if(thumb){
      const f=rtPic(thumb,x.name,0,()=>{
        if(!rule.page)rtLost(it,f,x);
        else it.querySelector('.rt-destination')?.append(mediaBadge(x));
      }), im=f.firstChild;
      im.addEventListener('load',()=>{
        if(rule.page)mediaPageThumb(im,thumb);
        else if(im.naturalHeight)fit(it,im.naturalWidth/im.naturalHeight);
        if(f.querySelector('.md-action'))mediaTone(im,f);
      });
      if(i===most-1&&n>most)f.append(h('span','rt-more','+'+(n-most)));
      it.append(f);
    }else if(movie){
      const f=h('span','rt-ph on');
      rtLost(it,f,x);
    }
    const action=rule.page||rule.doc||x.kind==='image'||movie;
    if(action&&!rule.doc)it.classList.add('rt-visual');
    if(named||action){
      const tx=h('span','rt-tx'), title=h('span','rt-destination');
      if(named||action||x.name)title.append(h('span','rt-nm',name));
      if(action){
        const photo=it.querySelector('.rt-ph');
        it.title=rule.text;
        if(!photo?.querySelector('.rt-more'))(photo||title).append(mediaBadge(x));
        title.classList.add('rt-title');
      }
      tx.append(title); if(x.say&&x.say!==name)tx.append(h('span','rt-sy',x.say)); it.append(tx);
    }
    box.append(it);
  });
  return b.look==='screens'?mediaScreens(n,box):box;
}
/* 첫 장면 그림을 못 받았으면 영상은 그 영상으로, 화면은 이름 한 줄로 남긴다. 결과가 통째로 사라지지 않게 */
function rtLost(it,f,x){
  if(x.kind==='video'){
    const v=h('video'); v.muted=true; v.playsInline=true; v.preload='metadata';
    v.setAttribute('aria-hidden','true');
    v.onloadedmetadata=()=>{ if(v.videoHeight) it.style.setProperty('--r',Math.max(.46,Math.min(3,v.videoWidth/v.videoHeight))) };
    v.onloadeddata=()=>mediaTone(v,f);
    v.src=mediaSrc(x.play_url||x.url)+'#t=0.1';
    f.querySelector('img')?.remove(); f.prepend(v); f.classList.add('on'); it.prepend(f); return;
  }
  if(!x.thumb) return it.remove();
  const s=h('span'); s.append(h('span','rt-nm',x.name||'화면 열기')); it.className='rt-lk'; it.replaceChildren(s,rtIcon('M6 3.5 10.5 8 6 12.5',16));
}
/* 답장, 번역, 안내 문구처럼 그대로 가져다 쓸 글(글 코드 상자나 여러 줄 인용). 읽는 글씨로 보이고 한 번에 복사한다 */
const rtWords=b=>b.t==='quote'&&/\n/.test((b.text||'').trim())||b.t==='code'&&/^(text|txt|plain|plaintext|글)?$/i.test(b.lang||'')&&/[가-힣]|[a-z]{2,}[,.!?]?\s+[a-z]{2,}/i.test(b.text||'')&&!/[{};=<>$]|^\s{2,}\S/m.test(b.text||'');
function rtPaper(b){
  const box=h('div','rt-paper'), p=h('p'), cp=h('button','rt-copy','복사');
  cp.type='button'; cp.addEventListener('pointerdown',mediaStop);
  cp.onclick=e=>{ e.stopPropagation(); copyText(p.textContent,'복사했어요'); cp.textContent='복사됨'; setTimeout(()=>{ cp.textContent='복사' },1500) };
  if(b.t==='quote') mdInline(p,b.text); else p.textContent=b.text;
  box.append(p,cp); return box;
}
/* 옆으로 넘기는 표는 넘길 것이 남은 쪽을 흐리게 */
function rtSwipe(wrap){
  const see=()=>wrap.classList.toggle('swipe',wrap.scrollLeft+wrap.clientWidth<wrap.scrollWidth-4);
  wrap.addEventListener('scroll',see,{passive:true}); new ResizeObserver(see).observe(wrap);
}
function rtPlay(){
  const pl=h('span','rt-pl'), s=rtSvg('svg',{width:18,height:18,viewBox:'0 0 18 18','aria-hidden':'true'});
  s.append(rtSvg('path',{d:'M5 2.6v12.8L15.4 9z',fill:'currentColor'})); pl.append(s); return pl;
}
function rtStat(rows){
  const box=h('div','rt-st'+(rows.length===1?' one':''));
  for(const x of rows){ const it=h('div'); it.append(h('span','rt-sy',x.name),h('b',null,x.value)); if(x.say) it.append(h('span','rt-sy',x.say)); box.append(it) }
  return box;
}
/* 답에 적힌 스레드 이름. 누르면 그 스레드: 넓은 화면은 옆 창(actions.js), 폰은 그 화면으로(page.html 의 roomSay) */
function rtThread(title,id){
  const it=h(id?'button':'span','rt-th'); it.title=title;   // 번호가 없으면 갈 곳 없이 이름만 구별한다
  if(id){ it.type='button'; it.dataset.do='thread'; it.dataset.id=id; it.setAttribute('aria-label',title+' 열기') }
  it.append(rtSvg('svg',{viewBox:'0 0 24 24','aria-hidden':'true'}),h('span',null,title));
  it.firstChild.append(rtSvg('path',{d:'M5 18.5V7a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H8.5z'}));
  return it;
}
/* 안내 한 줄. 줄 전체가 단추이거나 누를 것이 없는 자리라 이름표는 누르지 않는다 */
function rtSay(say){ return mdInline(h('span','rt rt-say'),plopT(say).replace(/\(plop:thread\/\d+\)/g,'(plop:thread/0)')).outerHTML }
/* 어느 스레드에 답장했는지. 말마다 이름이 놓이는 차례가 달라 문장을 먼저 옮기고 이름표를 끼운다 */
function rtReplyTo(title){ const [a,b='']=plopT('{1}에 답장','\n').split('\n'), it=h('span','rt rt-say'); it.append(a,rtThread(title,0),b); return it.outerHTML }
function rtLink(x){
  const a=rtOut('rt-lk',x.url), s=h('span'); s.append(h('span','rt-nm',x.title)); if(x.site&&x.site!==x.title) s.append(h('span','rt-sy',x.site));
  a.append(s,rtIcon('M6 3.5 10.5 8 6 12.5',16)); return a;
}
function rtVideo(v){
  const it=h('button','rt-it rt-vd'), f=v.thumb?rtPic(v.thumb,v.title):h('span','rt-ph');
  f.append(rtPlay());
  it.type='button'; it.setAttribute('aria-label',v.title+' 영상 보기'); it.append(f,h('span','rt-nm',v.title),h('span','rt-sy',[v.by,'YouTube'].filter(Boolean).join(' · ')));
  it.addEventListener('pointerdown',mediaStop);
  it.onclick=e=>{ e.stopPropagation(); if(!(vwApp()&&native('open',{url:v.url}))) viewOpen({kind:'frame',title:v.title,src:'https://www.youtube-nocookie.com/embed/'+v.id+'?autoplay=1&playsinline=1&rel=0',out:v.url,seen:'origin'}) };
  return it;
}

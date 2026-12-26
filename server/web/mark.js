/* 미리보기에 찍기: 고칠 곳을 누르면 그 자리에 핀이 서고, 바로 옆 칸에 적어 보낸다. 그림, 화면(HTML), 글에서 같다.
   plopMark.on({host, read, send, dock, fit, off})
     host  미리보기를 담은 칸(position 이 있어야 한다). 핀과 칸은 이 위에 한 겹으로 얹힌다
     read  지금 보이는 것 → {kind:'image'|'page'|'text', el} 또는 없음
     send  (marks) → Promise. marks = [{n, text, kind, quote, pic, x, y, path}]. x·y 는 그림 안의 비율(0~1), pic 은 핀을 그려 넣은 둘레 사진
     dock  true 를 돌려주면 적는 칸을 아래에 붙인다(좁은 화면). fit(px) 는 그만큼 미리보기를 줄이라는 부탁
     off   찍기를 끝냈을 때
   돌려주는 것: {arm(bool), armed(), redraw(), end()}
   plopMark.line(marks) 는 대화에 놓이는 내 말풍선 속(글씨가 아니라 HTML 조각) */
const plopMark=(()=>{
 const SEND='<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 15.6V4.9M5.3 9.4 10 4.7l4.7 4.7"/></svg>';
 const BIN='<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4.4 6h11.2M8 6V4.6h4V6M5.8 6l.6 9.4h7.2l.6-9.4"/></svg>';
 const PIN='<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4 16V9.6a6 6 0 1 1 6 6z"/></svg>';
 const CURSOR=`url("data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30"><path d="M3 27V14.6A12 12 0 1 1 15 27z" fill="#1a1a1a" stroke="#fff" stroke-width="2"/><path d="M15 10v10M10 15h10" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/></svg>')}") 3 27, crosshair`;
 const CSS=`
:host{position:absolute;inset:0;z-index:30;pointer-events:none;overflow:hidden;font:14px/1.5 var(--font,Pretendard,-apple-system,system-ui,sans-serif);letter-spacing:-.01em;color:var(--i);
 --i:var(--ink,var(--s-ink,#1a1a1a));--p:var(--paper,var(--s-bg,#fff));--m:var(--mute,var(--s-mute,#5f5f5f));--l:var(--edge,var(--s-line,#d8d8d8));--h:var(--hover,var(--s-fill,#f1f1f1))}
*{box-sizing:border-box;margin:0;font:inherit;letter-spacing:inherit}
button{border:0;background:none;color:inherit;padding:0;cursor:pointer;display:grid;place-items:center}
button:focus-visible{outline:2px solid var(--i);outline-offset:2px}
svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
.lit{position:absolute;border-radius:4px;background:color-mix(in srgb,var(--i) 10%,transparent)}
.lit.hover{background:color-mix(in srgb,var(--i) 6%,transparent)}
.lit.box{background:none;border-radius:8px;box-shadow:0 0 0 2px #1a1a1a,0 0 0 3.5px #fff}
.pin{position:absolute;left:0;top:0;width:28px;height:28px;margin:-28px 0 0;border-radius:50% 50% 50% 5px;background:#1a1a1a;color:#fff;box-shadow:0 0 0 2px #fff,0 3px 10px #0005;font-size:13px;font-weight:650;line-height:1;font-variant-numeric:tabular-nums;pointer-events:auto;touch-action:none;cursor:grab;transform-origin:0 100%}
.pin.side{margin:-24px 0 0 -24px;width:24px;height:24px;font-size:12px;border-radius:50% 50% 5px 50%;transform-origin:100% 100%}
.pin::before{content:"";position:absolute;inset:-8px}
.pin.held{cursor:grabbing}
.pin.new{animation:drop .26s cubic-bezier(.3,1.45,.5,1)}
.pin.sent{cursor:default}
.pin.sent b{width:14px;height:14px;border:2px solid #fff5;border-top-color:#fff;border-radius:50%;animation:turn .8s linear infinite;text-indent:-99px;overflow:hidden}
.pin.sent.ok b{animation:none;border:0;width:14px;height:14px;background:no-repeat center/14px url("data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14"><path d="M2.5 7.4 5.7 10.5 11.5 4" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>')}")}
.pin.gone{opacity:0;scale:.8;transition:opacity .2s,scale .2s}
.pin b{display:block;font-weight:inherit}
@keyframes drop{from{opacity:0;translate:0 -14px;scale:.7}}
@keyframes turn{to{rotate:360deg}}
.card{position:absolute;left:0;top:0;width:300px;max-width:min(72%,calc(100% - 24px));min-width:236px;display:flex;align-items:flex-end;gap:4px;padding:6px 6px 6px 16px;border-radius:20px;background:var(--p);border:1px solid var(--l);box-shadow:0 12px 36px #0002,0 2px 6px #0001;pointer-events:auto}
.card.in{animation:open .14s ease-out}
@keyframes open{from{opacity:0;scale:.96}}
textarea{flex:1;min-width:0;height:32px;max-height:132px;padding:5px 0;border:0;outline:0;resize:none;background:none;color:inherit;font-size:14px;line-height:22px;overflow:auto;scrollbar-width:none}
textarea::placeholder{color:var(--m);opacity:1}
.card button{flex:none;width:32px;height:32px;border-radius:16px;color:var(--m)}
.card button:hover{background:var(--h)}
.card .send{background:var(--i);color:var(--p);font-size:13px;font-weight:600;transition:opacity .12s}
.card .send:hover{background:var(--i)}
.card .send.wide{width:auto;padding:0 14px}
.card .send:disabled{opacity:.35;cursor:default}
[hidden]{display:none!important}
:host(.plop-mark-low) .card{left:12px;right:12px;width:auto;max-width:none;min-width:0;top:auto;border-radius:24px;padding:7px 7px 7px 18px;transform:none!important}
:host(.plop-mark-low) .pin.side{width:20px;height:20px;margin:-22px 0 0 -20px;font-size:11px}
:host(.plop-mark-low) textarea{height:36px;padding:7px 0;font-size:16px}
:host(.plop-mark-low) .card button{width:36px;height:36px;border-radius:18px}:host(.plop-mark-low) .card .send.wide{width:auto}
.ask{position:absolute;left:0;top:0;display:flex;align-items:center;gap:6px;height:34px;padding:0 14px 0 10px;border-radius:17px;background:#1a1a1a;color:#fff;font-size:13px;font-weight:600;box-shadow:0 0 0 1px #fff3,0 6px 20px #0003;pointer-events:auto;animation:open .12s ease-out}
.ask svg{width:16px;height:16px}
@media(prefers-reduced-motion:reduce){.pin.new,.card.in,.ask{animation:none}.pin.sent b{animation-duration:2.4s}.pin.gone{transition:none}}`;

 const norm=s=>String(s||'').replace(/\s+/g,' ').trim();
 const cut=(s,n)=>s.length>n?s.slice(0,n-1)+'…':s;
 const esc=s=>String(s).replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');

 /* ---- 화면(HTML) 안에서 도는 조각. 남이 만든 화면이라 서로 postMessage 로만 말한다 ---- */
 function within(){
  let on=false,box=null,raf=0,kept=null;const marks=new Map(),root=document.documentElement;
  const say=m=>parent.postMessage({plopMark:m},'*');
  const words=e=>String(e.getAttribute?.('aria-label')||e.alt||(/^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName)?e.placeholder||e.value:'')||e.innerText||e.textContent||'').replace(/\s+/g,' ').trim().slice(0,240);
  const pathOf=e=>{const p=[];for(;e&&e!==root&&p.length<6;e=e.parentElement){let s=e.tagName.toLowerCase();if(e.id){p.unshift(s+'#'+e.id);break}const same=e.parentElement?[...e.parentElement.children].filter(x=>x.tagName===e.tagName):[];if(same.length>1)s+=':nth-of-type('+(same.indexOf(e)+1)+')';p.unshift(s)}return p.join(' > ')};
  /* 바탕도 테두리도 없는 글 덩이는 빈 여백이 아니라 글이 놓인 만큼만 */
  const rectOf=r=>{
   let q=r.getBoundingClientRect();
   if(r.tagName&&r!==root&&!/^(IMG|SVG|VIDEO|CANVAS|IFRAME|INPUT|TEXTAREA|SELECT|BUTTON)$/i.test(r.tagName)){
    const c=getComputedStyle(r),g=document.createRange();g.selectNodeContents(r);const t=g.getBoundingClientRect();
    if(c.backgroundImage==='none'&&/, 0\)$|^transparent$/.test(c.backgroundColor)&&!parseFloat(c.borderTopWidth)&&t.width&&t.height)q=t}
   return {x:q.left,y:q.top,w:q.width,h:q.height}};
  /* 글자 한 조각이 아니라 그것이 든 덩이를 고른다. 화면을 거의 채우는 바탕은 고르지 않는다 */
  const under=(x,y)=>{
   let e=document.elementFromPoint(x,y);
   while(e&&e!==document.body&&e!==root&&(e.ownerSVGElement||/^inline$/.test(getComputedStyle(e).display)&&!/^(IMG|A|BUTTON|INPUT)$/.test(e.tagName)))e=e.ownerSVGElement||e.parentElement;
   if(!e||e===root||e===document.body)return null;
   const r=e.getBoundingClientRect();return r.width>innerWidth*.9&&r.height>innerHeight*.75?null:e};
  const outline=e=>{
   if(!box){box=document.createElement('div');box.style.cssText='position:fixed;left:0;top:0;pointer-events:none;z-index:2147483647;border-radius:8px;box-shadow:0 0 0 2px #1a1a1a,0 0 0 3.5px #fff;display:none';root.append(box)}
   const r=e&&rectOf(e);box.style.display=r?'block':'none';
   if(r)Object.assign(box.style,{width:r.w+6+'px',height:r.h+6+'px',transform:`translate(${r.x-3}px,${r.y-3}px)`})};
  const tell=()=>{raf=0;if(marks.size)say({at:[...marks].map(([id,m])=>{const r=rectOf(m.of);return {id,rect:m.range||m.el?r:null,x:m.of===root?m.fx-scrollX:r.x+m.fx*r.w,y:m.of===root?m.fy-scrollY:r.y+m.fy*r.h}})})};
  const soon=()=>{raf=raf||requestAnimationFrame(tell)};
  const picked=()=>{const s=getSelection();return s&&!s.isCollapsed&&s.toString().trim()?s.getRangeAt(0).cloneRange():null};
  const put=(id,x,y,range)=>{
   const el=range?null:under(x,y),of=range||el||root,r=rectOf(of);
   marks.set(id,{of,el,range,fx:of===root?x+scrollX:(x-r.x)/(r.w||1),fy:of===root?y+scrollY:(y-r.y)/(r.h||1)});
   say({hit:id,quote:range?range.toString().replace(/\s+/g,' ').trim().slice(0,240):el?words(el):'',range:!!range,page:[Math.round(x+scrollX),Math.round(y+scrollY),innerWidth],path:el?pathOf(el):range?pathOf(range.commonAncestorContainer.nodeType===1?range.commonAncestorContainer:range.commonAncestorContainer.parentElement):''});tell()};
  addEventListener('message',e=>{
   const m=e.source===parent&&e.data?.plopMark;if(!m)return;
   if('arm' in m){on=m.arm;root.style.setProperty('cursor',on?m.cursor:'');style.textContent=on?`*{cursor:${m.cursor}!important}`:'';outline(null)}
   if(m.put)put(m.put,m.x,m.y);
   if(m.take){const r=picked();if(r)put(m.take,0,0,r);getSelection().removeAllRanges()}
   if(m.kept&&kept){put(m.kept,0,0,kept);kept=null}
   if(m.drop)marks.delete(m.drop);
   if(m.show){const k=marks.get(m.show),r=k&&rectOf(k.of);if(r&&k.of!==root&&(r.y<60||r.y+r.h>innerHeight-20))scrollBy({top:r.y-innerHeight*.35,behavior:'smooth'})}});
  const style=document.createElement('style');root.append(style);
  const stop=e=>{if(on){e.preventDefault();e.stopImmediatePropagation()}};
  addEventListener('pointermove',e=>{if(on&&!e.buttons&&e.pointerType==='mouse')outline(under(e.clientX,e.clientY))},true);
  document.addEventListener('pointerleave',()=>outline(null));
  addEventListener('pointerdown',e=>{if(on)e.stopImmediatePropagation();else say({sel:null})},true);
  for(const k of ['submit','dblclick','auxclick'])addEventListener(k,stop,true);
  addEventListener('click',e=>{
   if(!on)return;stop(e);outline(null);const r=picked();
   if(r){getSelection().removeAllRanges();kept=r;return say({click:1,range:1})}
   say({click:1,x:e.clientX,y:e.clientY})},true);
  addEventListener('pointerup',()=>setTimeout(()=>{const r=!on&&picked();if(r)say({sel:rectOf(r)})}),true);
  addEventListener('scroll',()=>{soon();outline(null);if(!on)say({sel:null})},true);addEventListener('resize',soon);
  addEventListener('keydown',e=>{if(on&&e.key==='Escape')say({esc:1})},true);
  new ResizeObserver(soon).observe(root);say({ready:1})
 }
 const FRAME='<script>('+within.toString()+')()<\/script>';
 /* 화면에 위의 조각을 넣는다. 화면이 스스로 든 스크립트보다 먼저 듣게 맨 앞에 */
 const frame=html=>{const s=String(html||'');const m=/<head[^>]*>/i.exec(s)||/<html[^>]*>/i.exec(s)||/<!doctype[^>]*>/i.exec(s);return m?s.slice(0,m.index+m[0].length)+FRAME+s.slice(m.index+m[0].length):FRAME+s};

 /* ---- 읽는 법 셋. hit(x,y) 창 좌표 → 자리, spot(자리) → {x,y,lit:[사각형],side} ---- */
 function picture(im){
  const area=()=>{const b=im.getBoundingClientRect(),nw=im.naturalWidth||b.width,nh=im.naturalHeight||b.height,k=Math.min(b.width/nw,b.height/nh);return {x:b.left+(b.width-nw*k)/2,y:b.top+(b.height-nh*k)/2,w:nw*k,h:nh*k}};
  return {kind:'image',el:im,
   hit(x,y){const a=area(),fx=(x-a.x)/a.w,fy=(y-a.y)/a.h;return fx<0||fy<0||fx>1||fy>1?null:{x:fx,y:fy}},
   spot(p){const a=area();return {x:a.x+p.x*a.w,y:a.y+p.y*a.h}},
   tell(p,n,many){return {x:+p.x.toFixed(4),y:+p.y.toFixed(4),quote:'',pic:around(im,p,n,many)}}}
 }
 /* 찍은 곳 둘레를 핀과 함께 한 장으로. 대화의 말풍선과 일하는 AI 가 같은 것을 본다 */
 function around(im,p,n,many){
  try{
   const W=im.naturalWidth,H=im.naturalHeight,w=Math.min(W,Math.max(W*(many?.4:.62),Math.min(W,320)),H*1.6),h=w/1.6,c=document.createElement('canvas'),k=(c.width=640)/w;c.height=400;
   const sx=Math.max(0,Math.min(W-w,p.x*W-w/2)),sy=Math.max(0,Math.min(H-h,p.y*H-h/2)),g=c.getContext('2d'),x=(p.x*W-sx)*k,y=(p.y*H-sy)*k,r=many?66:34;
   g.fillStyle='#fff';g.fillRect(0,0,640,400);g.drawImage(im,sx,sy,w,h,0,0,640,400);
   const cx=Math.min(x+r,640-r-6),cy=Math.max(y-r,r+6);
   g.beginPath();g.arc(cx,cy,r,Math.PI,Math.PI*2.5);g.lineTo(cx-r,cy+r);g.closePath();g.fillStyle='#1a1a1a';g.strokeStyle='#fff';g.lineWidth=r/7;g.lineJoin='round';g.shadowColor='#0006';g.shadowBlur=16;g.stroke();g.shadowBlur=0;g.fill();
   g.fillStyle='#fff';g.font='650 '+(r-2)+'px Pretendard,-apple-system,sans-serif';g.textAlign='center';g.textBaseline='middle';g.fillText(n,cx,cy+1);
   return c.toDataURL('image/jpeg',.86)
  }catch{return ''}
 }
 const BLOCK='p,li,h1,h2,h3,h4,h5,h6,blockquote,td,th,pre,figure,dt,dd,summary,article,div';
 function writing(root){
  const cutter=typeof Intl.Segmenter==='function'?new Intl.Segmenter('ko',{granularity:'sentence'}):null;
  const has=(rs,x,y,pad)=>rs.some(r=>x>=r.left-pad&&x<=r.right+pad&&y>=r.top-pad&&y<=r.bottom+pad);
  /* 덩이 안의 글자 자리 → 범위 */
  const ranges=block=>{
   const nodes=[],walk=document.createTreeWalker(block,NodeFilter.SHOW_TEXT);let text='';
   for(let t;t=walk.nextNode();){if(t.parentElement.closest(BLOCK)!==block)continue;nodes.push([t,text.length]);text+=t.data}
   const at=i=>{let hit=nodes[0];for(const n of nodes)if(n[1]<=i)hit=n;return [hit[0],Math.min(i-hit[1],hit[0].data.length)]};
   const parts=cutter?[...cutter.segment(text)].map(s=>[s.index,s.segment]):[[0,text]];
   return parts.flatMap(([i,s])=>{const a=i+s.search(/\S/),b=i+s.trimEnd().length;if(!s.trim())return [];const r=document.createRange();r.setStart(...at(a));r.setEnd(...at(b));return [r]})
  };
  const find=(x,y)=>{
   const top=root.getRootNode().elementsFromPoint(x,y).find(e=>root.contains(e)&&e!==root);if(!top||top.matches('.plain-doc,.md')&&![...top.childNodes].some(n=>n.nodeType===3&&n.data.trim())){const k=[...root.querySelectorAll(BLOCK)].filter(e=>!e.querySelector(BLOCK)),d=e=>{const q=e.getBoundingClientRect();return Math.max(q.top-y,y-q.bottom,0)},c=k.sort((a,b)=>d(a)-d(b))[0];return c&&d(c)<22?near(c,x,y):null}
   if(top.tagName==='IMG'){const r=document.createRange();r.selectNode(top);return r}
   const b=top.closest(BLOCK);if(!b||!root.contains(b)||b===root)return null;
   if(/^(TD|TH|H\d)$/.test(b.tagName)){const r=document.createRange();r.selectNodeContents(b);return r}
   return ranges(b).find(r=>has([...r.getClientRects()],x,y,4))||near(b,x,y)
  };
  /* 줄 사이나 줄 끝을 눌러도 가장 가까운 문장을 고른다 */
  const near=(b,x,y)=>{let best=null,least=40;for(const r of ranges(b))for(const q of r.getClientRects()){const d=Math.max(q.top-y,y-q.bottom,0)*2+Math.max(q.left-x,x-q.right,0)*.2;if(d<least){least=d;best=r}}return best};
  const lines=r=>{const out=[];for(const q of r.getClientRects()){if(q.width<1)continue;const l=out.at(-1);if(l&&Math.abs(l.y+l.h/2-(q.top+q.height/2))<6){const x=Math.min(l.x,q.left);l.w=Math.max(l.x+l.w,q.right)-x;l.x=x;l.y=Math.min(l.y,q.top);l.h=Math.max(l.h,q.height)}else out.push({x:q.left,y:q.top,w:q.width,h:q.height})}return out};
  const grown=r=>lines(r).map(l=>({x:l.x-3,y:l.y-2,w:l.w+6,h:l.h+4}));
  const chosen=()=>{
   const home=root.getRootNode(),s=(home.getSelection?home:document).getSelection();let r=null;
   try{if(s?.getComposedRanges&&home!==document){const c=s.getComposedRanges({shadowRoots:[home]})[0];if(c&&!c.collapsed){r=document.createRange();r.setStart(c.startContainer,c.startOffset);r.setEnd(c.endContainer,c.endOffset)}}}catch{}
   if(!r&&s?.rangeCount&&!s.isCollapsed)r=s.getRangeAt(0).cloneRange();
   return r&&root.contains(r.commonAncestorContainer)&&norm(r.toString())?r:null
  };
  return {kind:'text',el:root,find,grown,chosen,clear:()=>document.getSelection()?.removeAllRanges(),
   hit(x,y){const r=find(x,y);return r&&{range:r}},
   spot(p){if(!p.range.startContainer.isConnected)return null;const lit=grown(p.range),f=lit[0];return f&&{x:f.x-3,y:f.y+f.h-1,lit,side:true}},
   tell(p){const q=norm(p.range.toString());return {quote:cut(q,240)}}}
 }
 function page(fr){
  return {kind:'page',el:fr,post:m=>fr.contentWindow?.postMessage({plopMark:m},'*'),
   scale:()=>{const b=fr.getBoundingClientRect();return {b,k:b.width/(fr.offsetWidth||b.width)}},
   spot(p){if(!p.at)return null;const {b,k}=this.scale(),r=p.at.rect,x=b.left+p.at.x*k,y=b.top+p.at.y*k;const box=r&&{x:b.left+r.x*k-3,y:b.top+r.y*k-3,w:r.w*k+6,h:r.h*k+6,box:!p.range};
    return p.range?{x:box.x-3,y:box.y+Math.min(box.h,26),lit:[box],side:true,clip:b}:{x,y,lit:box?[box]:[],clip:b}},
   tell(p){return {quote:cut(norm(p.quote),240),path:p.path||'',page:p.page}}}
 }

 const live=new Set();
 addEventListener('message',e=>{if(e.data?.plopMark)for(const s of live)s.heard(e)});

 function on(o){
  const box=document.createElement('div'),ui=box.attachShadow({mode:'open'});box.className='plop-mark';
  ui.innerHTML=`<style>${CSS}</style><div id="lits"></div><div id="hov"></div><div id="pins"></div>
   <form class="card" hidden><textarea rows="1" enterkeyhint="send" aria-label="여기를 어떻게 할까요?" placeholder="여기를 어떻게 할까요?"></textarea><button type="button" class="bin" title="지우기" aria-label="이 표시 지우기">${BIN}</button><button class="send" aria-label="보내기">${SEND}</button></form>`;
  const $=s=>ui.querySelector(s),card=$('.card'),ta=$('textarea'),sendB=$('.send'),bin=$('.bin'),pins=$('#pins'),lits=$('#lits'),hov=$('#hov');
  const sess={},marks=[];let armed=false,cur=null,rd=null,seq=0,raf=0,till=0,ask=null,busy=false,kb=0;
  o.host.append(box);
  const dock=()=>!!o.dock?.();
  const reader=()=>{const t=o.read();if(!t){rd=null;return null}if(rd?.el!==t.el){rd=(t.kind==='image'?picture:t.kind==='page'?page:writing)(t.el);if(rd.kind==='page')rd.post({arm:armed,cursor:CURSOR})}return rd};
  const drafts=()=>marks.filter(m=>!m.sent);

  /* ---- 그리기 ---- */
  function draw(){
   const b=box.getBoundingClientRect(),r=reader();let html='';
   for(const m of [...marks]){
    const s=r&&r.el===m.on&&r.spot(m.at);if(!s){if(r?.el!==m.on||!r)drop(m,true);else m.pin.style.visibility='hidden';continue}
    m.seen=s;const c=s.clip,x=s.x-b.left,y=s.y-b.top;
    m.pin.style.visibility=c&&(s.x<c.left-2||s.x>c.right+2||s.y<c.top-2||s.y>c.bottom+2)?'hidden':'';
    m.pin.classList.toggle('side',!!s.side);
    m.pin.style.transform=m.held?'':`translate(${s.side?Math.max(dock()?21:26,x):Math.min(b.width-30,Math.max(2,x))}px,${Math.max(s.side?26:30,Math.min(b.height-4,y))}px)`;
    if(m.held)m.pin.style.transform=`translate(${m.held[0]-b.left}px,${m.held[1]-b.top}px)`;
    if(!m.held&&m.pin.style.visibility!=='hidden'&&(m===cur||!s.lit?.[0]?.box))for(const l of s.lit||[])html+=lit(c?clipped(l,c):l,b);
   }
   if(lits.innerHTML!==html)lits.innerHTML=html;
   place(b)
  }
  const clipped=(l,c)=>{const x=Math.max(l.x,c.left+2),y=Math.max(l.y,c.top+2);return {...l,x,y,w:Math.min(l.x+l.w,c.right-2)-x,h:Math.min(l.y+l.h,c.bottom-2)-y}};
  const lit=(l,b,cls='')=>`<div class="lit ${l.box?'box':''} ${cls}" style="left:${l.x-b.left}px;top:${l.y-b.top}px;width:${l.w}px;height:${l.h}px"></div>`;
  function place(b=box.getBoundingClientRect()){
   if(card.hidden||!cur)return;
   if(dock()){card.style.bottom=Math.max(12,kb+8)+'px';return}
   const s=cur.seen;if(!s)return;
   const w=card.offsetWidth,h=card.offsetHeight,x=s.x-b.left,y=s.y-b.top,L=s.lit||[],G=10;let X,Y;
   if(L.length&&(s.side||L[0].h<b.height*.5)){   // 글과 화면의 한 덩이는 가리지 않게 그 아래(모자라면 위)
    const top=Math.min(...L.map(l=>l.y))-b.top,bot=Math.max(...L.map(l=>l.y+l.h))-b.top;
    X=s.side?Math.min(...L.map(l=>l.x))-b.left:x-14;Y=bot+G+h<=b.height-8?bot+G:top-G-h-(s.side?0:Math.max(0,28-(y-top)));
   }else if(x+38+w<=b.width-12){X=x+38;Y=y-14-h/2}
   else if(x-G-w>=12){X=x-G-w;Y=y-14-h/2}
   else{X=x-w/2;Y=y+18+h<=b.height-8?y+18:y-38-h}
   card.style.transform=`translate(${Math.round(Math.max(12,Math.min(b.width-w-12,X)))}px,${Math.round(Math.max(12,Math.min(b.height-h-12,Y)))}px)`
  }
  const tick=()=>{draw();raf=performance.now()<till?requestAnimationFrame(tick):0};
  const follow=(ms=350)=>{if(!marks.length&&!raf)return;till=performance.now()+ms;raf=raf||requestAnimationFrame(tick)};

  /* ---- 핀 ---- */
  function add(at){
   const m={id:++seq,at,text:'',on:rd.el,pin:document.createElement('button')};
   m.pin.type='button';m.pin.className='pin new';m.pin.innerHTML='<b></b>';marks.push(m);pins.append(m.pin);
   m.pin.addEventListener('animationend',()=>m.pin.classList.remove('new'),{once:true});
   m.pin.onpointerdown=e=>{if(m.sent||e.button)return;e.preventDefault();e.stopPropagation();m.pin.setPointerCapture(e.pointerId);const x0=e.clientX,y0=e.clientY,s=m.seen,side=s?.side;let far=false;
    m.pin.onpointermove=v=>{if(!far&&Math.hypot(v.clientX-x0,v.clientY-y0)<5)return;far=true;m.pin.classList.add('held');m.held=[s.x+v.clientX-x0,s.y+v.clientY-y0];follow(60)};
    m.pin.onpointerup=m.pin.onpointercancel=v=>{m.pin.onpointermove=m.pin.onpointerup=m.pin.onpointercancel=null;m.pin.classList.remove('held');const h=m.held;m.held=null;
     if(far&&v.type==='pointerup'){const q=side?[h[0]+16,h[1]-10]:h;if(rd.kind==='page'){const {b,k}=rd.scale();rd.post({put:m.id,x:(q[0]-b.left)/k,y:(q[1]-b.top)/k})}else{const a=rd.hit(...q);if(a)m.at=a}}
     open(m);follow()}};
   m.pin.onkeydown=e=>{if((e.key==='Enter'||e.key===' ')&&!m.sent){e.preventDefault();open(m)}};
   number();return m
  }
  function number(){const d=drafts();d.forEach((m,i)=>{m.n=i+1;m.pin.firstChild.textContent=i+1;m.pin.setAttribute('aria-label',(i+1)+'번 표시')});dress()}
  function dress(){
   const d=drafts().filter(m=>(m===cur?ta.value:m.text).trim()).length;
   sendB.classList.toggle('wide',d>1);if(sendB.dataset.n!==String(d)){sendB.dataset.n=d;sendB.innerHTML=d>1?d+'곳 보내기':SEND}
   sendB.disabled=!d||busy;bin.hidden=!cur||!(cur.kept||ta.value.trim()||drafts().length>1);
   ta.style.height='';if(ta.scrollHeight>ta.clientHeight+2)ta.style.height=Math.min(132,ta.scrollHeight)+'px'
  }
  function open(m,fresh){
   if(cur&&cur!==m)keep();cur=m;const was=card.hidden;card.hidden=false;ta.value=m.text;dress();
   if(was||fresh){card.classList.remove('in');void card.offsetWidth;card.classList.add('in')}
   box.classList.toggle('plop-mark-low',dock());draw();ta.focus({preventScroll:true});ta.setSelectionRange(ta.value.length,ta.value.length);
   if(dock()){o.fit?.(card.offsetHeight+20+kb);if(rd?.kind==='text'){const l=m.seen?.lit?.at(-1),v=o.host.getBoundingClientRect(),low=v.bottom-card.offsetHeight-kb-32;if(l&&l.y+l.h>low)o.scroll?.(l.y+l.h-low)}if(rd?.kind==='page')rd.post({show:m.id})}
   follow(500)
  }
  /* 적은 것은 남기고, 적지 않은 핀은 거둔다 */
  function keep(){if(!cur)return;cur.text=ta.value;cur.kept=true;if(!cur.text.trim())drop(cur);cur=null}
  function shut(){keep();card.hidden=true;o.fit?.(0);draw()}
  function drop(m,quiet){const i=marks.indexOf(m);if(i<0)return;marks.splice(i,1);if(rd?.kind==='page')rd.post({drop:m.id});if(cur===m){cur=null;card.hidden=true;o.fit?.(0)}m.pin.remove();if(!quiet)number();else dress()}
  function put(at){   // 새 자리를 눌렀다. 아직 아무것도 적지 않았으면 핀을 옮긴다
   if(cur&&!ta.value.trim()&&!cur.kept){const m=cur;m.at=at;m.pin.classList.remove('new');void m.pin.offsetWidth;m.pin.classList.add('new');open(m,true);return m}
   keep();const m=add(at);open(m,true);return m
  }
  /* ---- 누르기 ---- */
  let down=null;
  const inside=e=>e.composedPath().includes(box);
  const pd=e=>{down=inside(e)?null:[e.clientX,e.clientY];if(down&&ask)hush()};
  const tap=e=>{
   if(!armed||busy||inside(e)||!down)return;const r=reader();if(!r||r.kind==='page')return;
   const far=Math.hypot(e.clientX-down[0],e.clientY-down[1]);if(r.kind==='image'&&far>7)return;
   if(!e.composedPath().some(n=>n===r.el||n===o.host))return;
   const sel=r.kind==='text'&&far>4&&r.chosen(),at=sel?{range:sel}:far<8&&r.hit(e.clientX,e.clientY);
   if(!at){if(cur&&!ta.value.trim())shut();return}
   e.preventDefault();e.stopPropagation();if(sel)r.clear();hov.innerHTML='';put(at)
  };
  const glide=e=>{   // 글 위를 지나면 어느 문장인지 옅게
   if(marks.length&&e.buttons)follow(120);
   if(!armed||e.pointerType!=='mouse')return;const r=reader();if(r?.kind!=='text')return;
   const at=!e.buttons&&!inside(e)&&r.hit(e.clientX,e.clientY),b=box.getBoundingClientRect(),h=at?r.grown(at.range).map(l=>lit(l,b,'hover')).join(''):'';if(hov.innerHTML!==h)hov.innerHTML=h
  };
  /* 찍기를 켜지 않아도, 글을 끌어 고르면 그 자리에서 부탁할 수 있다 */
  const hush=()=>{ask?.remove();ask=null};
  function offer(rect,go){
   hush();const b=box.getBoundingClientRect();ask=document.createElement('button');ask.type='button';ask.className='ask';ask.innerHTML=PIN+'<span>여기 고치기</span>';ui.append(ask);
   const w=ask.offsetWidth,x=Math.max(8,Math.min(b.width-w-8,rect.x-b.left+rect.w/2-w/2)),y=rect.y-b.top-42;ask.style.left=x+'px';ask.style.top=(y<8?rect.y+rect.h-b.top+8:y)+'px';
   ask.onpointerdown=e=>e.preventDefault();ask.onclick=()=>{hush();sess.arm(true,true);go()}
  }
  const up=()=>setTimeout(()=>{const r=!armed&&reader();if(r?.kind!=='text')return;const c=r.chosen();if(!c)return hush();const l=r.grown(c);if(l[0])offer(l[0],()=>{r.clear();put({range:c})})});
  sess.heard=e=>{
   const r=reader();if(r?.kind!=='page'||e.source!==r.el.contentWindow)return;const m=e.data.plopMark,by=id=>marks.find(x=>x.id===id);
   if(m.ready)r.post({arm:armed,cursor:CURSOR});
   if(m.esc)esc_();
   if('sel' in m){if(!m.sel)hush();else if(!armed){const {b,k}=r.scale();offer({x:b.left+m.sel.x*k,y:b.top+m.sel.y*k,w:m.sel.w*k,h:m.sel.h*k},()=>{const n=put({});r.post({take:n.id})})}}
   if(m.click&&armed&&!busy){const n=put({});r.post(m.range?{kept:n.id}:{put:n.id,x:m.x,y:m.y})}
   if(m.hit){const n=by(m.hit);if(n)Object.assign(n.at,{quote:m.quote,path:m.path,range:m.range,page:m.page})}
   if(m.at){for(const a of m.at){const n=by(a.id);if(n)n.at.at=a}follow(80)}
  };
  function esc_(){if(cur)shut();else sess.arm(false)}

  /* ---- 보내기 ---- */
  async function send(){
   if(busy)return;if(cur)cur.text=ta.value;
   for(const m of drafts())if(!m.text.trim())drop(m);
   const list=drafts();if(!list.length||!rd)return;number();
   const out=list.map(m=>({n:m.n,text:m.text.trim(),kind:rd.kind,...rd.tell(m.at,m.n,list.length>1)}));
   busy=true;card.hidden=true;cur=null;o.fit?.(0);sess.arm(false);
   for(const m of list){m.sent=true;m.pin.classList.add('sent');m.pin.setAttribute('aria-label','고치는 중')}draw();
   try{await o.send(out)}
   catch{for(const m of list){m.sent=false;m.pin.classList.remove('sent')}number();busy=false;sess.arm(true,true);open(list.at(-1));return}
   busy=false
  }
  card.onsubmit=e=>{e.preventDefault();send()};
  ta.oninput=()=>{dress();place();if(dock())o.fit?.(card.offsetHeight+20+kb)};
  bin.onclick=()=>{drop(cur);const d=drafts();if(!d.length)card.hidden=true};
  ui.addEventListener('keydown',e=>{e.stopPropagation();
   if(e.target===ta&&e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();send()}
   if(e.key==='Escape'){e.preventDefault();if(cur&&!cur.kept)drop(cur);else shut()}});
  const key=e=>{if(e.key==='Escape'&&(armed||cur)&&!inside(e)){e.preventDefault();e.stopImmediatePropagation();esc_()}};
  const vv=window.visualViewport,keys=()=>{const h=vv?Math.max(0,innerHeight-vv.height-vv.offsetTop):0;if(h===kb)return;kb=h;if(cur&&dock())o.fit?.(card.offsetHeight+20+kb);follow()};

  const H=o.host,ev=[[H,'pointerdown',pd,true],[H,'click',tap,true],[H,'pointermove',glide,true],[H,'pointerup',up,true],[H,'scroll',()=>{hov.innerHTML='';hush();follow()},true],[H,'wheel',()=>follow(),{capture:true,passive:true}],[window,'keydown',key,true],[window,'resize',()=>follow(),false],...(vv?[[vv,'resize',keys,false],[vv,'scroll',keys,false]]:[])];
  for(const a of ev)a[0].addEventListener(a[1],a[2],a[3]);
  const size=new ResizeObserver(()=>follow());size.observe(H);
  live.add(sess);
  Object.assign(sess,{
   armed:()=>armed,has:()=>drafts().length,redraw:()=>{reader();follow(600)},
   arm(v,quiet){if(v===armed)return;armed=v;hush();hov.innerHTML='';const r=reader();if(r?.kind==='page')r.post({arm:v,cursor:CURSOR});H.style.cursor=v&&r?.kind==='image'?CURSOR:v&&r?.kind==='text'?CURSOR:'';H.toggleAttribute('data-marking',v);
    if(!v&&!busy){card.hidden=true;for(const m of drafts())drop(m)}
    if(!quiet||v)o.off&&o.off(v)},
   /* 고친 것이 나왔다: 도는 핀이 끝났다는 표시로 바뀌고 사라진다 */
   finish(){for(const m of marks.filter(m=>m.sent)){m.pin.classList.add('ok');setTimeout(()=>{m.pin.classList.add('gone');setTimeout(()=>drop(m,true),220)},900)}},
   end(){sess.arm(false);live.delete(sess);cancelAnimationFrame(raf);for(const a of ev)a[0].removeEventListener(a[1],a[2],a[3]);size.disconnect();H.style.cursor='';box.remove()}
  });
  return sess
 }

 /* 내 말풍선 속. 그림은 핀이 선 둘레 사진, 글과 화면은 짚은 말을 함께 */
 const line=marks=>`<div class="marked${marks.length>1?' many':''}">`+marks.map(m=>`<div>${marks.length>1&&!m.pic?`<i>${m.n}</i>`:''}${m.pic?`<img src="${esc(m.pic)}" alt="표시한 곳" width="640" height="400">`:m.quote?`<q>${esc(cut(m.quote,120))}</q>`:''}<span>${esc(m.text)}</span></div>`).join('')+'</div>';
 const said=marks=>marks.length===1?marks[0].text:marks.map(m=>m.n+'. '+m.text).join('\n');
 return {on,line,said,frame,icon:PIN}
})();

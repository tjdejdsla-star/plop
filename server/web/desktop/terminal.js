/* 터미널 탭: 작업이 낸 글과, 이 컴퓨터에 열린 껍데기. 껍데기의 글을 칸에 놓는 일은 screen.js 가 한다 */
const PAST=5000,LINE=16;   // 지난 글로 남겨 둘 줄, 한 줄의 높이(terminal.css 와 같게)
const KEYS={Enter:'\r',Backspace:'\x7f',Tab:'\t',Escape:'\x1b',F1:'\x1bOP',F2:'\x1bOQ',F3:'\x1bOR',F4:'\x1bOS',
 ...Object.fromEntries(Object.entries({Insert:2,Delete:3,PageUp:5,PageDown:6,F5:15,F6:17,F7:18,F8:19,F9:20,F10:21,F11:23,F12:24}).map(([k,n])=>[k,`\x1b[${n}~`]))};
const MOVES={ArrowUp:'A',ArrowDown:'B',ArrowRight:'C',ArrowLeft:'D',Home:'H',End:'F'};
/* 글쇠가 껍데기에 보낼 글. 글자는 입력칸(input)으로 들어오므로 여기서는 빈 글을 준다 */
function keyText(e,arrows){
 const with_=1+(e.shiftKey?1:0)+(e.altKey?2:0)+(e.ctrlKey?4:0),k=/^[ -~]$/.test(e.key)?e.key:/^Key[A-Z]$/.test(e.code)?e.code[3]:e.key;
 if(MOVES[k])return with_>1?`\x1b[1;${with_}${MOVES[k]}`:(arrows?'\x1bO':'\x1b[')+MOVES[k];
 if(k==='Tab'&&e.shiftKey)return '\x1b[Z';
 if(KEYS[k])return (e.altKey?'\x1b':'')+KEYS[k];
 if(k.length>1||e.ctrlKey&&e.altKey)return '';   // AltGr 로 치는 글자
 if(e.ctrlKey)return k===' '?'\0':/[@-_a-z]/i.test(k)?String.fromCharCode(k.toUpperCase().charCodeAt(0)&31):'';
 return e.altKey&&!APPLE?'\x1b'+k:''
}
const styles=new Map();
function styleOf(look){
 let v=styles.get(look);if(v!=null)return v;
 let [fg,bg,flags]=look.split('|');const has=k=>flags.includes(k);
 if(has('r'))[fg,bg]=[bg||'var(--term-paper)',fg||'var(--term-ink)'];
 v=[fg&&'color:'+fg,bg&&'background:'+bg,has('b')&&'font-weight:650',has('d')&&'opacity:.62',has('i')&&'font-style:italic',(has('u')||has('s'))&&'text-decoration:'+(has('u')?'underline ':'')+(has('s')?'line-through':'')].filter(Boolean).join(';');
 if(styles.size>4000)styles.clear();
 styles.set(look,v);return v
}
/* 글꼴에 없는 글자는 다른 글꼴에서 와서 너비가 다르다. 칸이 밀리지 않게 너비를 정해 준다 */
const cell=(c,wide)=>wide?`<b>${esc(c)}</b>`:c<'\u2190'||c>='\u2500'&&c<'\u25a0'?esc(c):`<i>${esc(c)}</i>`;
/* 줄 속의 웹 주소: [{at,end,url}]. 다음 줄로 이어진 것은 온전한 주소가 아니라서 빼고, 모든 곳에서 듣는다는 주소(0.0.0.0)는 열 수 있는 것으로 바꾼다 */
function links({text,wrap}){
 if(!text.includes('/'))return [];
 const line=text.map(c=>c>' '&&c<='~'?c:' ').join('');
 return [...line.matchAll(/\bhttps?:\/\/[^\s"'<>`]*[\w/#=&-]/g)].map(m=>({at:m.index,end:m.index+m[0].length,url:m[0].replace(/\/\/(0\.0\.0\.0|\[::\])/,'//localhost')})).filter(m=>!wrap||m.end<text.length)
}
function lineHTML(l,at=-1){
 let end=l.text.length,out='',run='',last='';
 while(end>at+1&&l.text[end-1]===' '&&!l.look[end-1])end--;
 const flush=()=>{if(run)out+=last?`<span ${last==='cursor'?'class="cursor"':`style="${styleOf(last)}"`}>${run}</span>`:run;run=''};
 const urls=links(l);let url=urls.shift();
 for(let x=0;x<end;x++){
  const c=l.text[x],look=x===at?'cursor':l.look[x];if(!c)continue;
  if(look!==last||x===url?.at){flush();last=look}
  if(x===url?.at)out+=`<a href="${esc(url.url)}" target="_blank" rel="noopener noreferrer">`;
  run+=cell(c,l.text[x+1]==='');
  if(x+1===url?.end){flush();out+='</a>';url=urls.shift()}
 }
 flush();return out
}
class Shell{
 constructor(pre,{id,alive}){
  Object.assign(this,{pre,id,alive,at:0,frame:0,fails:0,sent:0,line:null,closed:false,ask:new AbortController(),queue:Promise.resolve()});
  const make=(tag,cls)=>{const el=document.createElement(tag);el.className=cls;return pre.appendChild(el)};
  this.past=make('div','scrolled');this.now=make('div','rows');this.input=make('textarea','typing');
  Object.assign(this.input,{autocapitalize:'off',autocomplete:'off',spellcheck:false,readOnly:!alive});
  this.input.setAttribute('aria-label',tl('터미널 입력'));
  this.screen=new Screen(...this.room());
  this.listen();this.connect();
  (this.sizes=new ResizeObserver(()=>{clearTimeout(this.fitting);this.fitting=setTimeout(()=>this.fit(),80)})).observe(pre)
 }
 close(){
  this.closed=true;this.ask.abort();this.sizes.disconnect();clearTimeout(this.fitting);cancelAnimationFrame(this.frame);this.line?.close()
 }
 // ---------------------------------------------------------------- 잇기
 connect(){
  const url=new URL((API||'')+`/term/${encodeURIComponent(this.id)}/ws?since=${this.at}`,location.href);url.protocol=url.protocol.replace('http','ws');
  const line=this.line=new WebSocket(url);
  line.onopen=()=>{this.fails=0;this.tellSize()};
  line.onmessage=e=>{
   const m=JSON.parse(e.data);
   if(m.type==='data'){this.at=m.next;this.write(m.data)}else if(m.type==='exit')this.end(m.exit)
  };
  line.onclose=()=>{
   if(this.closed||this.ended)return;
   if(++this.fails>2)this.poll();else setTimeout(()=>{if(!this.closed)this.connect()},500)
  }
 }
 async poll(){   // 웹소켓이 막힌 길(보안 프로그램, 원격)에서는 물어서 받는다
  this.tellSize();
  while(!this.closed)try{
   const r=await jget(`/term/${encodeURIComponent(this.id)}?since=${this.at}&wait=10`,this.ask.signal);
   this.at=r.next;this.write(r.data);if(!r.alive&&!r.data){this.end(r.exit);return}
  }catch{await new Promise(done=>setTimeout(done,2000))}
 }
 say(m){
  if(!this.alive)return;
  if(this.line?.readyState===1){this.line.send(JSON.stringify(m));return}
  const path=`/term/${encodeURIComponent(this.id)}/${m.type}`;
  this.queue=this.queue.then(()=>post(path,m)).catch(e=>{if(m.type==='input')message(failure(e,'보냈는지 확인하지 못했어요. 다시 눌러 주세요'))})
 }
 type(data){if(data){this.say({type:'input',data});this.pre.scrollTop=this.pre.scrollHeight}}
 end(exit){
  this.ended=true;this.alive=false;this.input.readOnly=true;this.later();
  if(q('#command'))q('#command').disabled=true;
  sayEnd(exit==='restart'?null:exit)
 }
 // ---------------------------------------------------------------- 그리기
 write(data){
  const s=this.screen;s.write(data);
  if(s.gone.length>PAST)s.gone.splice(0,s.gone.length-PAST);   // 보이지 않는 창에서는 그리지 않아 쌓인다
  this.later()
 }
 later(){this.frame||=requestAnimationFrame(()=>{this.frame=0;this.draw()})}
 draw(){
  const {screen:s,past,now,pre}=this;
  if(s.busy&&performance.now()-this.drawn<150){this.later();return}   // 프로그램이 한 장을 다 그릴 때까지
  this.drawn=performance.now();
  const low=pre.scrollHeight-pre.clientHeight-pre.scrollTop<LINE*2;
  if(s.cleared){past.textContent='';s.cleared=false}
  for(const l of s.gone.splice(0))this.leave(l);
  while(past.childElementCount>PAST)past.firstChild.remove();
  past.hidden=!!s.main;
  const line=s.lines[s.y],at=!s.cursor||!this.alive?-1:line.text[s.col]===''?s.col-1:s.col;
  if(this.spot?.line!==line||this.spot.at!==at){if(this.spot)this.spot.line.html=null;line.html=null;this.spot={line,at}}
  s.lines.forEach((l,i)=>{
   l.node||=document.createElement('div');
   if(l.html===null)l.node.innerHTML=l.html=lineHTML(l,l===line?at:-1);
   if(now.children[i]!==l.node)now.insertBefore(l.node,now.children[i]||null)
  });
  while(now.childElementCount>s.rows)now.lastChild.remove();
  this.input.style.transform=`translate(${s.col*this.width}px,${now.offsetTop+s.y*LINE}px)`;
  if(low)pre.scrollTop=pre.scrollHeight
 }
 leave(l){   // 지난 글은 줄이 아니라 문단이다. 이어진 줄을 붙여 두면 너비가 바뀌어도 알아서 접힌다
  const {past}=this,html=lineHTML(l);l.node?.remove();
  if(this.open&&past.lastChild)past.lastChild.insertAdjacentHTML('beforeend',html);
  else{const el=document.createElement('div');el.innerHTML=html;past.append(el)}
  this.open=l.wrap
 }
 // ---------------------------------------------------------------- 크기
 room(){
  const ruler=document.createElement('span');ruler.textContent='0'.repeat(50);this.now.prepend(ruler);
  const {clientWidth:w,clientHeight:h}=this.pre;
  this.width=ruler.getBoundingClientRect().width/50||7.8;ruler.remove();
  this.pre.style.setProperty('--cell',this.width+'px');
  this.now.style.paddingBottom=h%LINE+'px';   // 남는 높이로 지난 글의 끝자락이 보이지 않게
  return [clamp(20,Math.floor(w/this.width),500),clamp(5,Math.floor(h/LINE),200)]
 }
 fit(){if(this.pre.clientWidth&&this.screen.resize(...this.room())){this.tellSize();this.later()}}
 tellSize(){this.say({type:'resize',cols:this.screen.cols,rows:this.screen.rows})}
 // ---------------------------------------------------------------- 치기
 listen(){
  const {pre,input}=this;
  pre.onclick=()=>{if(!picked())input.focus({preventScroll:true})};
  pre.onpaste=e=>{e.preventDefault();this.paste(e.clipboardData.getData('text'))};
  pre.addEventListener('wheel',e=>this.wheel(e),{passive:false});
  input.oninput=e=>{if(!e.isComposing)this.flush()};
  input.addEventListener('compositionstart',()=>{this.from=input.selectionStart;input.classList.add('composing')});
  input.addEventListener('compositionend',()=>{this.from=null;setTimeout(()=>this.flush())})
 }
 /* 받침이 다음 글자로 옮겨 가기도 해서(안+ㅏ=아나), 조합이 끝난 글은 입력칸의 글을 보고 보낸다. 다음 글자를 벌써 조합하고 있으면 그 앞까지만 */
 flush(){
  const {input}=this,all=input.value,upto=this.from??all.length;
  this.type(all.slice(this.sent,upto).replace(/\n/g,'\r'));this.sent=upto;
  if(this.from==null){input.value='';this.sent=0;input.classList.remove('composing')}
 }
 paste(text){
  text=text.replace(/\r?\n/g,'\r');
  this.type(this.screen.pastes?'\x1b[200~'+text.replaceAll('\x1b','')+'\x1b[201~':text)
 }
 wheel(e){
  const s=this.screen;if(!s.main&&!s.mouse||e.ctrlKey)return;
  e.preventDefault();this.rolled=(this.rolled||0)+e.deltaY*(e.deltaMode?LINE:1);
  const n=Math.trunc(this.rolled/(LINE*2));if(!n)return;this.rolled-=n*LINE*2;
  const one=s.mouse?`\x1b[<${n<0?64:65};${s.col+1};${s.y+1}M`:(s.arrows?'\x1bO':'\x1b[')+(n<0?'A':'B');
  this.type(one.repeat(Math.min(6,Math.abs(n))))
 }
 /* 앱의 단축키보다 먼저 받는다. 껍데기가 쓸 글쇠였으면 true */
 key(e){
  const k=e.key.toLowerCase();
  if(e.metaKey)return false;
  if(k==='f6'&&e.ctrlKey){e.preventDefault();(q('.term-tabs .chosen')||q('#inspect-tabs button'))?.focus();return true}   // Tab 도 껍데기가 쓰므로 나가는 글쇠를 따로 둔다
  if(e.ctrlKey&&(k==='c'&&picked()||k==='v'&&!APPLE)||e.shiftKey&&k==='insert')return true;   // 복사와 붙이기는 브라우저가 한다
  const data=this.alive?keyText(e,this.screen.arrows):'';
  if(data){e.preventDefault();e.stopImmediatePropagation();this.flush();this.type(data)}
  else if(k.length===1&&!e.ctrlKey)this.input.focus({preventScroll:true});   // 글을 고른 채로 치기 시작했다
  return true
 }
}
const picked=()=>!!String(ui.getSelection?.()||getSelection());

let termSeq=0,termTimeout,shell=null;
function sayEnd(exit){X.termEnd=tl('종료됨')+(exit!=null?' · '+exit:'');if(X.tab==='terminal')renderFooter()}
function cancelTerm(){termSeq++;X.termEnd='';clearTimeout(termTimeout);terminalRequest?.abort();shell?.close();shell=null}
async function loadTerms(){
 cancelTerm();const seq=termSeq,where=outputPlace();
 const got=await jget('/term').catch(()=>null);
 if(seq!==termSeq||X.tab!=='terminal')return;
 X.shells=asList(got?.shells);X.terms=asList(got?.terms).filter(t=>t.where===where&&(t.alive||t.exit==='restart'||t.id===X.term)).sort((a,b)=>a.started-b.started);   // 스스로 끝낸 것은 보던 자리에만 남긴다
 if(X.term&&!X.terms.some(t=>t.id===X.term))X.term=null;
 const current=X.terms.find(t=>t.id===X.term);
 const tabs=`<div class="term-tabs">${X.job?textBtn('term-select','작업 출력',X.term||X.raw?'':'chosen')+textBtn('term-select','나온 그대로',!X.term&&X.raw?'chosen':'',{raw:1}):''}${X.terms.map(t=>textBtn('term-select',t.title||'쉘',t.id===X.term?'chosen':'',{tid:t.id})).join('')}</div>`;
 const reads=!current&&X.job&&!X.raw;
 setHtml('#output',tabs+`<div class="terminal">${reads?`<div class="cmds" tabindex="0" data-job="${X.job}" data-i18n-keep aria-label="작업 출력"></div>`:`<pre class="${current?'shell':''}" tabindex="0" data-i18n-keep aria-label="터미널 출력"></pre>`}
  ${current?.alive?`<form id="run"><input id="command" autocapitalize="off" autocomplete="off" spellcheck="false" aria-label="터미널 명령" placeholder="명령 입력">${icon('term-interrupt','실행 중단','stop')}${icon('term-write','입력 보내기','up')}</form>`:''}</div>`);
 renderFooter();
 if(reads)return void readWork(q('.cmds'),seq);
 const log=q('.terminal pre');log.textContent='';
 if(current)shell=new Shell(log,current);else if(X.job)jobOutput(log,seq);else log.textContent=tl('열린 터미널이 없어요')
}
function jobOutput(log,seq){
 let since=0;terminalRequest=new AbortController();
 async function poll(){
  try{
   const r=await jget('/term/job/'+X.job+'?since='+since+'&wait='+(since?10:0),terminalRequest.signal);
   if(seq!==termSeq||X.tab!=='terminal')return;
   const bottom=log.scrollHeight-log.clientHeight-log.scrollTop<26;
   const data=String(r.data||'').replace(/\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07]*\x07)/g,'').replace(/\r(?!\n)/g,'\n');
   if(data)log.textContent=(log.textContent+data).slice(-220000);
   since=r.next||0;if(bottom)log.scrollTop=log.scrollHeight;
   if(r.alive)termTimeout=setTimeout(poll,650);
   else{
    if(!log.textContent)log.textContent=tl('나온 글이 없어요');
    sayEnd(r.exit)
   }
  }catch{if(seq===termSeq)log.textContent+='\n'+tl('나온 글을 받지 못했어요')}
 }
 poll()
}
async function newTerm(kind,run=''){
 const where=outputPlace();if(!where){message('프로젝트나 스레드를 골라 주세요');return}
 if(kind)write('shell',kind);
 const [cols,rows]=shell?.room()||[80,24],result=await post('/term',{where,cols,rows,shell:kind||read('shell',''),run,title:run});
 if(!result.id||outputPlace()!==where)return;
 X.term=result.id;await loadTerms();shell?.input.focus({preventScroll:true})
}
/* 껍데기 고르기와, 이 폴더에 적혀 있는 명령(package.json 등) */
async function termShells(){
 const mine=read('shell','')||X.shells[0]?.id;
 const got=await jget('/term/scripts?'+new URLSearchParams({where:outputPlace()})).catch(()=>null),scripts=asList(got?.scripts);
 popup('shells','새 터미널',X.shells.map(s=>option('term-new',s.name,'',{shell:s.id},'',s.id===mine?ic('check'):'')).join('')+
  (scripts.length?'<h3>이 폴더의 명령</h3>'+scripts.map(s=>option('term-new',s.name,'',{run:s.cmd},s.cmd)).join(''):''))
}
/* 이 컴퓨터에서 도는 서버. 끄기는 이름을 보인 다음에만, plop 이 띄우지 않은 것은 한 번 더 묻고 한다 */
const portName=r=>(r.label||r.title||r.proc)+' · '+r.port,portOf=port=>X.ports.find(r=>r.port===+port);
async function portList(){
 X.ports=asList((await jget('/ports')).ports);
 const from=r=>r.term?'터미널':r.job?'작업 #'+r.job:'';
 popup('ports','열린 포트',X.ports.map(r=>option('port',portName(r),'',{port:r.port},(r.label||r.title||r.proc)===r.proc?'':r.proc,`<small>${from(r)}</small>`)).join('')||'<p>실행 중인 서버가 없어요.</p>')
}
function portMenu(port){
 const r=portOf(port);if(!r)return;
 popup('port',portName(r),`<p><span>이 컴퓨터에서 실행 중인 프로그램</span> <b data-i18n-keep>${esc(r.proc)}</b></p>`,
  textBtn(r.mine?'stop-port':'end-port','끄기','soft',{port:r.port})+`<a class="text primary" href="${esc(r.url)}" target="_blank" rel="noopener noreferrer">브라우저로 열기</a>`)
}
function portEnd(port){
 const r=portOf(port);if(!r)return;
 popup('end-port','이 프로그램을 끌까요?',`<p><b data-i18n-keep>${esc(r.proc+' · '+portName(r))}</b></p><p>plop 이 실행한 프로그램이 아니에요. 저장하지 않은 내용이 있으면 사라질 수 있어요.</p>`,
  textBtn('dismiss','취소','soft')+textBtn('stop-port','끄기','primary',{port:r.port}))
}
async function portStop(port){
 const r=portOf(port);dismiss();if(!r)return;
 await post('/ports/kill',{port:r.port,pid:r.pid});await portList()
}
function terminalWrite(){
 const el=q('#command');
 if(!shell||!el||el.disabled)return;
 shell.type(el.value+'\r');el.value=''
}

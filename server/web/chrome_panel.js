// The row that links the plop extension in the user's Chrome, and the dialog with its three steps.
const at='/internal/direct/chrome';
async function api(action){
  const r=await fetch(at,action?{method:'POST',headers:{'Content-Type':'application/json','X-Plop-Settings':'direct'},body:JSON.stringify({action})}:{cache:'no-store'});
  const data=await r.json();
  if(!r.ok)throw new Error(data.error||'서버에 연결할 수 없어요.');
  return data;
}
export function mount(host){
  host.innerHTML=`<h2 class="s3t">Chrome</h2>
<div class="s3x"><div class="s3r two"><div class="s3n"><b>plop 확장 프로그램</b><small data-c="note"></small></div><div class="s3v"><span class="s3q" data-c="state"></span><button type="button" class="s3b" data-c="open" hidden></button><button type="button" class="s3b q" data-c="off" hidden>해제</button></div></div></div>
<p class="s3e" role="alert" data-c="error" hidden></p>
<div class="direct-scrim" data-c="scrim" hidden></div>
<div class="direct-form" role="dialog" aria-modal="true" aria-label="Chrome 연결" tabindex="-1" data-c="form" hidden>
  <h3>Chrome 연결</h3>
  <div class="s3r two"><div class="s3n"><b>plop 폴더 만들기</b><small>Mac 암호를 한 번 물어요. 다른 프로그램이 확장을 바꾸지 못하게 지켜요.</small></div><span class="s3q" data-c="made" hidden>만들었어요</span><button type="button" class="s3b dk" data-c="lay">만들기</button></div>
  <div class="s3r two"><div class="s3n"><b>개발자 모드 켜기</b><small>Chrome 주소창에 chrome://extensions 를 붙여 넣고, 오른쪽 위에서 켜요.</small></div><button type="button" class="s3b" data-c="address">주소 복사</button></div>
  <div class="s3r two"><div class="s3n"><b>plop 폴더 끌어다 놓기</b><small>폴더 보기를 누르고, 골라져 있는 chrome-plop 폴더를 그 화면에 놓아요.</small></div><button type="button" class="s3b" data-c="show">폴더 보기</button></div>
  <p class="direct-hint" role="status" data-c="say">폴더를 놓으면 저절로 이어져요. 이미 설치했으면 30초쯤 걸려요.</p>
  <p class="direct-hint" role="alert" data-c="no" hidden></p>
  <div class="direct-acts"><button type="button" class="s3b q" data-c="close">닫기</button></div>
</div>`;
  const el=k=>host.querySelector('[data-c='+k+']');
  let over=false,opened=false,timer,now={};
  function fail(e){const at=el(opened?'no':'error');for(const k of ['no','error'])el(k).hidden=true;if(e){at.hidden=false;at.textContent=e.message;}}
  function draw(d){
    now=d;
    const old=d.paired&&!d.laid;   // plop was updated, or the files were changed
    el('state').textContent=old?'업데이트 필요':d.on?'연결됨':d.paired?'연결 끊김':'';
    el('note').textContent=old?'확장 프로그램을 새 판으로 바꿔야 해요. Mac 암호를 한 번 물어요.':d.paired&&!d.on?'Chrome 을 켜면 저절로 다시 이어져요.':'로그인해 둔 웹사이트의 일을 Codex 와 Gemini 도 맡아요. 결제와 제출은 하지 않아요.';
    el('open').hidden=d.on&&!old;el('open').textContent=old?'업데이트':d.paired?'다시 연결':'연결하기';
    el('off').hidden=!d.paired;
    el('lay').hidden=d.laid;el('made').hidden=!d.laid;
    el('address').disabled=el('show').disabled=!d.laid;
    if(opened&&d.on)shut();
  }
  async function look(){
    clearTimeout(timer);
    try{
      let d=await api();
      if(opened&&!d.on&&d.laid&&!d.waiting)d=await api('start');   // a new extension is let in for ten minutes
      if(over)return;
      draw(d);
    }catch(_){}   // The server may be restarting. Ask again next time.
    if(!over&&(opened||now.paired))timer=setTimeout(look,opened?1500:now.on?15000:4000);
  }
  async function act(action){
    fail();
    try{draw(await api(action));}catch(e){fail(e);}
  }
  async function lay(button){   // waits while the password dialog is open
    button.disabled=true;
    await act('lay');
    button.disabled=false;
    if(opened&&now.laid)el('address').focus();
    look();
  }
  function shut(){
    if(!opened)return;
    opened=false;
    el('form').hidden=el('scrim').hidden=true;
    (now.on?el('off'):el('open')).focus();
  }
  async function copy(button,text){
    const was=button.textContent;
    try{await navigator.clipboard.writeText(text);button.textContent='복사했어요';}
    catch(_){button.textContent='복사하지 못했어요';}
    setTimeout(()=>button.textContent=was,1600);
  }
  el('open').onclick=()=>{
    if(now.paired&&!now.laid)return lay(el('open'));
    opened=true;
    fail();
    el('form').hidden=el('scrim').hidden=false;
    el(now.laid?'address':'lay').focus();
    look();
  };
  el('lay').onclick=()=>lay(el('lay'));
  el('address').onclick=()=>copy(el('address'),'chrome://extensions');
  el('show').onclick=()=>act('show');
  el('off').onclick=()=>{if(confirm('plop 이 Chrome 을 쓰지 못하게 할까요?'))act('off').then(()=>el('open').focus());};
  el('close').onclick=el('scrim').onclick=shut;
  el('form').onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();shut();}};
  window.addEventListener('focus',look);
  look();
  return ()=>{over=true;clearTimeout(timer);window.removeEventListener('focus',look);};
}

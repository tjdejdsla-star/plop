// The row that links the plop extension in the user's Chrome, and the dialog with its two steps.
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
  <div class="s3r two"><div class="s3n"><b>개발자 모드 켜기</b><small>Chrome 주소창에 chrome://extensions 를 붙여 넣고, 오른쪽 위에서 켜요.</small></div><button type="button" class="s3b" data-c="address">주소 복사</button></div>
  <div class="s3r two"><div class="s3n"><b>plop 폴더 끌어다 놓기</b><small>폴더 보기를 누르고, 골라져 있는 chrome-plop 폴더를 그 화면에 놓아요.</small></div><button type="button" class="s3b" data-c="show">폴더 보기</button></div>
  <p class="direct-hint" role="status" data-c="say">폴더를 놓으면 저절로 이어져요.</p>
  <details class="direct-hint"><summary>이미 설치했는데 이어지지 않아요</summary><p>Chrome 의 확장 프로그램 메뉴에서 plop 을 누르고 연결 글을 붙여 넣으세요. <button type="button" class="s3k2" data-c="code">연결 글 복사</button></p></details>
  <div class="direct-acts"><button type="button" class="s3b q" data-c="close">닫기</button></div>
</div>`;
  const el=k=>host.querySelector('[data-c='+k+']');
  let over=false,opened=false,timer,now={};
  function fail(e){el('error').hidden=!e;el('error').textContent=e?e.message:'';}
  function draw(d){
    now=d;
    el('state').textContent=d.on?'연결됨':d.paired?'연결 끊김':'';
    el('note').textContent=d.paired&&!d.on?'Chrome 을 켜면 저절로 다시 이어져요.':'로그인해 둔 웹사이트의 일을 Codex 와 Gemini 도 맡아요. 결제와 제출은 하지 않아요.';
    el('open').hidden=d.on;el('open').textContent=d.paired?'다시 연결':'연결하기';
    el('off').hidden=!d.paired;
    if(opened&&d.on)shut();
  }
  async function look(){
    clearTimeout(timer);
    try{
      let d=await api();
      if(opened&&!d.on&&!d.code)d=await api('start');   // the code lives ten minutes
      if(over)return;
      draw(d);
    }catch(_){}   // The server may be restarting. Ask again next time.
    if(!over&&(opened||now.paired))timer=setTimeout(look,opened?1500:15000);
  }
  async function act(action){
    fail();
    try{draw(await api(action));}catch(e){shut();fail(e);}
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
  el('open').onclick=async()=>{
    opened=true;
    el('form').hidden=el('scrim').hidden=false;
    el('address').focus();
    await act('start');
    look();
  };
  el('address').onclick=()=>copy(el('address'),'chrome://extensions');
  el('code').onclick=()=>copy(el('code'),now.code||'');
  el('show').onclick=()=>act('show');
  el('off').onclick=()=>{if(confirm('plop 이 Chrome 을 쓰지 못하게 할까요?'))act('off').then(()=>el('open').focus());};
  el('close').onclick=el('scrim').onclick=shut;
  el('form').onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();shut();}};
  window.addEventListener('focus',look);
  look();
  return ()=>{over=true;clearTimeout(timer);window.removeEventListener('focus',look);};
}

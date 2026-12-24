// 설정 › 이 컴퓨터 › 기기의 "화면 보기". 보는 동안 화면 위에 떠 있는 표시는 앱이 띄운다.
// 화면을 plop 이 직접 내주는 컴퓨터(윈도우)에서만 보인다. macOS 는 화면 공유가 맡는다.
const WATCH={now:null, busy:false, asking:false, far:false};   // far: 폰에서 연 plop. 이 주소는 컴퓨터 앞에서만 답한다
async function screenLoad(){
  if(!FEAT||!+FEAT.macview||WATCH.asking||WATCH.far) return;
  WATCH.asking=true;
  try{
    const r=await fetch(API+'/internal/macview',{cache:'no-store'});
    WATCH.far=r.status===403;
    screenKeep(r.ok?await r.json():null);
  }catch(_){}
  WATCH.asking=false;
}
function screenKeep(said){
  const own=said&&said.own?said:null, was=JSON.stringify(WATCH.now);
  WATCH.now=own;
  if(JSON.stringify(own)!==was) hp4Re();
}
function screenSwitch(act,on,label){
  return `<button type="button" class="s3sw" role="switch" data-s3="${act}" aria-checked="${!!on}" aria-label="${esc(label)}"${WATCH.busy?' disabled':''}></button>`;
}
function screenBox(){
  const s=WATCH.now;
  if(!s) return '';
  const rows=[s3r('폰에서 이 Mac 화면 보기',screenSwitch('swon',s.on,'폰에서 이 Mac 화면 보기'),s.on?'':'켜면 연결한 폰에서 이 Mac 을 보고 다룰 수 있어요')];
  if(s.on&&s.password){
    const spaced=s.password.replace(/(\d{4})(\d{4})/,'$1 $2');
    rows.push(s3r('화면 보기 암호',`<span class="s3q swpw">${esc(spaced)}</span><button type="button" class="s3b" data-s3="swnew"${WATCH.busy?' disabled':''}>바꾸기</button>`,'폰에서 화면을 처음 열 때 적어요'));
    rows.push(s3r('집 밖에서도 화면 보기',screenSwitch('swfar',s.relay,'집 밖에서도 화면 보기'),s.relay?'':'지금은 같은 Wi-Fi 에서만 보여요'));
    // 한 대뿐이면 맨 위의 스위치와 같은 말이다
    const devices=HP4.lk&&HP4.lk.devices.length>1?HP4.lk.devices:[];
    devices.forEach(d=>{ const name=d.name||'이름 없는 기기';
      rows.push(s3r(esc(name),`<button type="button" class="s3sw" role="switch" data-s3="swdev" data-v="${esc(d.id)}" aria-checked="${!!d.screen}" aria-label="${esc(name)}"></button>`)); });
  }
  const who=[...new Set(s.watching.map(w=>w.name).filter(Boolean))].join(', ');
  if(s.watching.length) rows.push(s3r('지금 보는 중','<button type="button" class="s3b" data-s3="swcut">끊기</button>',esc(who)));
  return s3box('화면 보기',rows);
}
async function screenDo(path,body,done){
  WATCH.busy=true; hp4Re();
  try{
    const said=await post('/internal/macview/'+path,body);
    if(said&&said.own) screenKeep(said); else await screenLoad();
    if(done) wToast(done);
  }catch(_){ wToast('바꾸지 못했어요. 잠시 뒤 다시 해 주세요'); }
  WATCH.busy=false; hp4Re();
}
function screenClick(act,id){
  const s=WATCH.now;
  if(!s) return false;
  if(act==='swon') screenDo('turn',{on:!s.on},s.on?'화면 보기를 껐어요':'');
  else if(act==='swnew') screenDo('password',{},'암호를 바꿨어요. 폰에서 새 암호를 적어 주세요');
  else if(act==='swcut') screenDo('stop',{});
  else if(act==='swfar') screenDo('relay',{on:!s.relay});
  else if(act==='swdev'){
    const d=HP4.lk.devices.find(x=>String(x.id)===id);
    if(d){ d.screen=!d.screen; screenDo('allow',{id,on:d.screen}); }
  }
  else return false;
  return true;
}
let screenSaid='';
function screenState(state){
  const said=JSON.stringify(state&&state.macview||null);
  if(said!==screenSaid){ screenSaid=said; screenLoad(); }
}

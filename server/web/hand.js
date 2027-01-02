/* 무엇으로 눌렀는가(docs/디자인.md 7)와 누른 것을 놓치지 않기. 손가락이 아니면 화면의 전환을 짧게 끝내고, 크게 넘치던 것은 아주 살짝만 되튀게 한다. 손가락과 물방울은 그대로다 */
const byHand=(()=>{
 const touch=!matchMedia('(any-pointer:fine)').matches,WET='.drop,.bub,#labels,.lab,.talk,.askstrip,.comb,#home-say,#home-flow,[data-at=engine]';
 const FLAT='cubic-bezier(.2,.8,.2,1)',TAP='linear(0,0.055,0.182,0.337,0.491,0.629,0.745,0.836,0.904,0.952,0.984,1.004,1.015,1.019,1.02,1.018,1.015,1.012,1.009,1.007,1)';   // 스프링 0.24초, 감쇠 0.78
 const MOVE=['transform','translate','scale'];   // 자리를 밀지 않는 것만, 그것도 폭 320 까지의 작은 것만 되튄다
 let by='finger';
 addEventListener('pointerdown',e=>{by=e.pointerType==='mouse'?'mouse':'finger'},true);
 // 터치 화면에서도 키보드로 보내면 말풍선은 키 입력 속도를 따른다.
 addEventListener('keydown',e=>{if(['Enter',' ','Escape','Tab'].includes(e.key)||e.key.startsWith('Arrow'))by='key'},true);
 const run=e=>{
  if(by==='finger'||(touch&&by==='key')||e.target.closest(WET))return;
  const a=e.target.getAnimations({subtree:!!e.pseudoElement}).find(a=>a.transitionProperty===e.propertyName&&(a.effect.pseudoElement||'')===e.pseudoElement);if(!a)return;
  const {duration,delay,easing}=a.effect.getTiming(),most=by==='key'?100:250,over=/\b1\.\d/.test(easing);
  if(over)a.effect.updateTiming(by==='mouse'&&MOVE.includes(e.propertyName)&&!(e.target.offsetWidth>320)?{duration:280,delay:0,easing:TAP}:{duration:Math.min(duration,most),delay:0,easing:FLAT});
  else if(duration+delay>most)a.effect.updateTiming({duration:most,delay:0,easing:FLAT})
 };
 const listen=root=>root.addEventListener('transitionrun',run);   // 그림자 안의 전환은 밖으로 나오지 않아 자리마다 듣는다
 listen(document);
 /* 누르는 사이 화면이 새로 그려지면 브라우저는 누름을 버린다. 같은 자리에 같은 단추가 다시 있으면 이어 준다. 길게 누른 것은 다른 뜻일 수 있어 두고 본다 */
 let held=null;const same=b=>JSON.stringify([{...b.dataset},b.getAttribute('aria-label')||b.textContent]);
 addEventListener('pointerdown',e=>{
  const el=!e.button&&e.composedPath()[0]?.closest?.('button');
  // 결과 미리보기는 resultCard가 카드와 파일을 함께 확인해서 한 번만 연다.
  const preview=el&&el.matches('[data-card] .rc-file[data-preview-src],[data-card] .rt-page[data-preview-src]');
  held=el&&!preview?{el,root:el.getRootNode(),is:same(el),at:e.timeStamp}:null
 },true);
 addEventListener('pointercancel',()=>{held=null},true);
 addEventListener('pointerup',e=>{
  const was=held;held=null;if(!was||was.el.isConnected||e.timeStamp-was.at>450)return;
  const now=was.root.elementFromPoint(e.clientX,e.clientY)?.closest('button');
  if(now&&!now.disabled&&same(now)===was.is)now.click()
 },true);
 return {listen,input:()=>by}
})();

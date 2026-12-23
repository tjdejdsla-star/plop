/* 결과 아래의, 서버로 바로 가는 단추(되돌리기, 그래도 합치기, 버리기, PR 만들기). 무엇을 할 수 있는지는 서버가 고르고(next 의 do: post), 여기서는 한 번 묻고 보낸다 */
const stepsOf=kind=>asList(X.panel?.next).filter(n=>n.do===kind&&n.label&&(n.level!=='expert'||!easy()));
const serverSteps=()=>stepsOf('post').filter(n=>/^\/[\w/-]+$/.test(n.url||''));
const serverStep=nid=>serverSteps().find(n=>n.id===nid);
const stepLinks=()=>stepsOf('link').filter(n=>n.level==='expert'&&/^https:\/\//.test(n.url||''))
 .map(n=>`<a class="text" target="_blank" rel="noopener noreferrer" href="${esc(n.url)}">${esc(n.label)}</a>`).join('');
const stepButtons=()=>serverSteps().map(n=>textBtn('step',n.label,'',{nid:n.id})).join('')+stepLinks();
/* 옛 머리 줄에만 있던 '링크로 보내기'. 끝난 일의 결과에서만 */
const shareButton=()=>X.job&&X.panel?.status==='done'?textBtn('share','링크로 보내기'):'';
function askStep(nid){
 const step=serverStep(nid);
 if(step)popup('step',step.label,`<p>${esc(step.ask||'')}</p>`,textBtn('dismiss','취소','soft')+textBtn('step-go',step.label,'primary',{nid}))
}
async function sendStep(nid){
 const step=serverStep(nid);if(!step||X.pending.has(step.url))return;
 X.pending.add(step.url);
 /* 큰 저장소를 합치는 데 걸리는 만큼 기다린다 */
 try{const r=await post(step.url,step.body||{},180000);message(r?.say||'했어요');if(r?.made===false&&/^https:\/\//.test(r.url||''))window.open(r.url,'_blank','noopener')}
 catch(e){message(failure(e,'하지 못했어요. 다시 해 주세요'))}
 finally{X.pending.delete(step.url)}
 loadPanel(true)
}

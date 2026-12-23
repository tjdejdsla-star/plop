/* 결과 아래의, 서버로 바로 가는 단추(되돌리기, 그래도 합치기, 버리기). 무엇을 할 수 있는지는 서버가 고르고(next 의 do: post), 여기서는 한 번 묻고 보낸다 */
const serverSteps=()=>asList(X.panel?.next).filter(n=>n.do==='post'&&n.label&&/^\/[\w/-]+$/.test(n.url||'')&&(n.level!=='expert'||!easy()));
const serverStep=nid=>serverSteps().find(n=>n.id===nid);
const stepButtons=()=>serverSteps().map(n=>textBtn('step',n.label,'',{nid:n.id})).join('');
function askStep(nid){
 const step=serverStep(nid);
 if(step)popup('step',step.label,`<p>${esc(step.ask||'')}</p>`,textBtn('dismiss','취소','soft')+textBtn('step-go',step.label,'primary',{nid}))
}
async function sendStep(nid){
 const step=serverStep(nid);if(!step||X.pending.has(step.url))return;
 X.pending.add(step.url);
 /* 큰 저장소를 합치는 데 걸리는 만큼 기다린다 */
 try{const r=await post(step.url,step.body||{},180000);message(r?.say||'했어요');if(/^https:\/\//.test(r?.url||''))window.open(r.url,'_blank','noopener')}
 catch(e){message(failure(e,'하지 못했어요. 다시 해 주세요'))}
 finally{X.pending.delete(step.url)}
 loadPanel(true)
}

// 결과 글에는 실패 사유도 들어온다. 집계, 세부 보기와 모아 묻기가 같은 판정을 쓴다.
const resultLabels={done:'완료',failed:'실패',canceled:'취소',running:'진행 중',waiting:'대기',unknown:'미확인',interrupted:'검토 중단',human:'직접 확인',fail:'검토 실패'};
function resultStatus(r){
 if(r.status==='done'){
  if(r.returnPending)return 'waiting';
  if(!r.verification||r.verification==='pass')return 'done';
  return ['fail','interrupted','human'].includes(r.verification)?r.verification:'unknown'
 }
 if(['planning','queued'].includes(r.status))return 'waiting';
 return ['failed','canceled','running'].includes(r.status)?r.status:'unknown'
}
function resultProgress(r){
 const parts=[r.returnPending?'하위 결과 대기':resultLabels[resultStatus(r)]];
 if(r.status==='done'&&!r.returnPending){
  if(r.verification==='pass')parts.push('검토 통과');
  const where={'in':'원본에 반영',held:'반영 보류',run:'반영 중',off:'미반영'}[r.application];
  if(typeof where==='string')parts.push(where)
 }
 return parts.join(' · ')
}
function resultCounts(rows){
 const counts={};let usable=0;
 for(const r of rows){
  const state=resultStatus(r);
  counts[state]=(counts[state]||0)+1;
  if(state==='done'&&String(r.text||'').trim())usable++
 }
 const summary=Object.entries(resultLabels).filter(([k])=>counts[k]).map(([k,v])=>v+' '+counts[k]).join(' · ');
 return {summary,combine:usable>1}
}

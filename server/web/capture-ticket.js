// 원격 접수에 답이 오지 않으면 새로고침한 뒤에도 같은 번호를 쓴다.
// 본문, 주소, 첨부 파일은 저장하지 않는다. 첨부 순서는 의미가 있다.
async function postWithTicket(path,body,ms){
  if(path!=='/capture'||!body?.mac||body.mac==='here') return postRetry(path,body,ms,0,0);
  const {rid,...fields}=body;
  let key, ticket=rid||('web-'+Date.now().toString(36)+Math.random().toString(36).slice(2));
  try{
    const sorted=(_,v)=>v&&typeof v==='object'&&!Array.isArray(v)
      ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v;
    const bytes=new TextEncoder().encode(JSON.stringify([API,path,fields],sorted));
    const hash=await crypto.subtle.digest('SHA-256',bytes);
    key='plop.capture.waiting.'+Array.from(new Uint8Array(hash),x=>x.toString(16).padStart(2,'0')).join('');
    const old=localStorage.getItem(key);
    if(old&&/^[A-Za-z0-9_-]{8,64}$/.test(old)) ticket=old;
    else localStorage.setItem(key,ticket);
  } catch(_){} // 저장을 막은 탭도 같은 화면에서는 기존 전송 번호를 유지한다.
  const reply=await postRetry(path,{...fields,rid:ticket},ms,0,0);
  const id=n=>Number.isSafeInteger(n)&&n>0, parts=reply?.parts===undefined?[]:reply.parts;
  const received=Array.isArray(parts)&&(parts.length?parts.every(p=>id(p?.id)):
    [reply?.talk?.id,reply?.talk?.reply_id,reply?.route?.me_id,reply?.route?.trace_id,reply?.msg?.id,reply?.memo?.id].some(id));
  if(!received||reply?.error!=null||reply?.ok!==undefined&&reply.ok!==true)
    throw new Error('접수 응답을 확인하지 못했어요. 같은 내용으로 다시 확인해 주세요.');
  try{ if(key&&localStorage.getItem(key)===ticket) localStorage.removeItem(key); }catch(_){}
  return reply;
}

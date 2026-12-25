// A response must identify the write. HTTP success alone can also mean an empty proxy response.
const decisionReceipts=(()=>{
  const closed=new Set();
  const validID=n=>Number.isSafeInteger(n)&&n>0;
  const isWrite=path=>path==='/msg'||/^\/(?:ask\/[1-9]\d*|asks\/selected|msg\/[1-9]\d*\/(?:read|reply))$/.test(path);
  function check(path,j){
    if(!isWrite(path)) return j;
    const ok=j && j.error==null && j.ok!==false && (
      path==='/asks/selected' ? Array.isArray(j.decided)&&j.decided.every(validID) :
      (path==='/msg'||path.endsWith('/reply')) ? validID(j.id) : j.ok===true
    );
    if(!ok) throw Object.assign(new Error(j?.ok===false&&typeof j.say==='string'&&j.say||'응답을 확인하지 못했어요. 다시 시도해 주세요'),{plop:true});
    return j;
  }
  // Late events can contain the previous inbox. Keep this small and local to the current page.
  function finish(ids){
    for(const id of ids){
      if(!validID(+id)) continue;
      closed.add(+id);
      if(closed.size>128) closed.delete(closed.values().next().value);
    }
  }
  const has=id=>closed.has(+id);
  return {check,finish,has,isWrite,active:asks=>asks.filter(a=>!has(a.id))};
})();

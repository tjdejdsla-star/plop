/* 목록 하나를 읽는 자리. 한 번에 하나만 읽고, 바꾸는 동안 오간 읽기는 옛것이라 버리고 다시 읽는다.
   버리지 않으면 방금 지우거나 끈 것이 다음에 물을 때까지 되살아나 있다 */
function freshRead(get,put){
  let on=false,again=false,changing=0;
  const load=()=>{
    if(on) return;
    if(changing){ again=true; return; }
    on=true; again=false;
    get().then(r=>{ on=false; if(again||changing) load(); else put(r); },()=>{ on=false; if(again) load(); });
  };
  const during=change=>{
    changing++; if(on) again=true;
    const end=()=>{ if(!--changing&&again) load(); };
    change.then(end,end);
  };
  return {load,during,busy:()=>on||again};
}

/* 다시 만든 시안의 앞 판. 단추 하나에서 판을 고르면 그 자리의 시안이 그 판으로 바뀐다. 보기만 하고 지금 판은 그대로다. */
const draftRounds=(()=>{
  const past=it=>Array.isArray(it.past_drafts)?it.past_drafts:[];
  const now=it=>{ const d=it.drafts;return (d?.all_items?.length?d.all_items:d?.items)||[] };
  const name=n=>n+'차 시안';
  const old=(it,s)=>past(it).find(r=>r.round===s.round);
  return {
    old,
    items:(it,s)=>old(it,s)?.items||now(it),
    /* live 는 지금 판이 이 카드에 보이는지. 내 차례에서 고르는 중이면 여기에는 앞 판만 있다 */
    button(it,s,b,live){
      if(!past(it).length)return '';
      const r=old(it,s), label=r?name(r.round):live?name(it.drafts.round):'이전 시안';
      return b('rounds:'+(live?1:0),label+ic('chev'),'rc-rounds','aria-haspopup="menu"');
    },
    rows(it,s,live,show){
      const at=old(it,s)?.round, row=n=>[name(n),()=>show(n),at===n];
      const rows=past(it).map(r=>row(r.round));
      if(live)return [[name(it.drafts.round),()=>show(null),!at],...rows];
      return at?[...rows,['접기',()=>show(null)]]:rows;
    },
  };
})();

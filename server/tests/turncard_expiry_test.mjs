// node server/tests/turncard_expiry_test.mjs
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const start=1700000000000;
let now=start, poll, resume;
const timers=new Map();
const api=vm.runInNewContext(readFileSync(new URL('../web/turncard.js',import.meta.url),'utf8')+'\nturnCard',{
  Date:{now:()=>now}, esc:String, ic:()=>'', D:{}, plopParts:{},
  document:{addEventListener(type,fn){if(type==='visibilitychange')resume=fn}},
  setInterval(fn,ms){if(ms===20000)poll=fn},
  setTimeout(fn,ms){timers.set(fn,now+ms);return fn},
  clearTimeout(fn){timers.delete(fn)}
});
const root=lines=>({addEventListener(){},querySelectorAll:q=>q==='[data-tc-until]'?lines:[]});
const lines=[], slotted=[];
api.listen({...root(lines),host:root(slotted)});
const draw=until=>api.cards([{title:'메일',card:{kind:'ask',ref:'ask:1',until,text:'메일을 보낼까요?'}}])
  .match(/data-tc-until="[^"]+">([^<]*)/u)?.[1];
function mount(where,ms){
  const until=(now+ms)/1000;
  const el={dataset:{tcUntil:String(until)},textContent:draw(until)};
  where.push(el);
  return el;
}

// 같은 카드를 계속 보는 경우와, 시간이 지난 뒤 새로 여는 경우.
const first=mount(lines,25000);
assert.equal(first.textContent,'곧 만료돼요');
now+=42000;
poll();
assert.equal(first.textContent,'만료됐어요');
assert.equal(draw((start+25000)/1000),'만료됐어요');
assert.equal(timers.size,0);

// 다른 카드의 시간이 더 짧으면 그 시각에 먼저 갱신한다. 화면을 다시 그리지 않는다.
const later=mount(lines,60000), earlier=mount(slotted,25000);
assert.equal(later.textContent,'1분 남음');
function wake(ms){
  assert.equal(timers.size,1);
  const [[fn,at]]=[...timers];
  assert.equal(at,now+ms);
  now=at;
  timers.delete(fn);
  fn();
}
wake(1);
assert.equal(later.textContent,'곧 만료돼요');
wake(24999);
assert.equal(earlier.textContent,'만료됐어요');
assert.equal(later.textContent,'곧 만료돼요');
now+=35000;
resume();
assert.equal(later.textContent,'만료됐어요');
assert.equal(timers.size,0);

assert.equal(draw(undefined),undefined);
assert.equal(draw(null),undefined);
assert.equal(draw('잘못된 시각'),undefined);
for(const [ms,label] of [[-1,'만료됐어요'],[0,'만료됐어요'],[1,'곧 만료돼요'],
  [59999,'곧 만료돼요'],[60000,'1분 남음'],[7199999,'119분 남음'],[7200000,'2시간 남음']]){
  assert.equal(draw((now+ms)/1000),label);
}
console.log('권한 카드 만료 전후, 동시 표시, 화면 복귀 확인');

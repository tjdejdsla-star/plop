// Run under Node, with no Hub connection. Keep the real date helpers and the request coordinator together.
import {readFileSync} from 'node:fs';
import {strict as assert} from 'node:assert';
import vm from 'node:vm';

const html = readFileSync(new URL('../web/index.html', import.meta.url), 'utf8');
const src = readFileSync(new URL('../web/calendar-data.js', import.meta.url), 'utf8');
const helpers = html.slice(html.indexOf('var DAYS={}'), html.indexOf('/* 그날의 일정:'));
assert(helpers && html.includes(src.trim()));
const agenda = html.slice(html.indexOf('function dayItems('), html.indexOf('function calFill('));
const gradeEnv = vm.createContext({DAYS:{},D:{mine:[]}});
vm.runInContext(agenda, gradeEnv);
const key='2026-12-14';
gradeEnv.DAYS[key]={agents:[{agent:'plop',events:[{title:'치과',time:'15:00'},{title:'여행',off:true}]},
  {agent:'meeting',label:'일터',line:[{title:'회의',time:'09:00',tag:'1팀'}],events:[{title:'치과',time:'15:00'}],due:[{title:'견적서',day:key},{title:'끝난 것',done:true}]}]};
assert.deepEqual(Array.from(gradeEnv.dayItems(key), x=>[x.time,x.title,x.sub,!!x.off,!!x.due]),[
  ['','여행','쉬는 날',true,false],['','견적서','일터',false,true],['09:00','회의','1팀',false,false],['15:00','치과','',false,false]
]);
console.log('OK 일정 모으기, 같은 일정 한 번만, 끝난 마감 빼기');
const flush = () => new Promise(resolve => setImmediate(resolve));
const a = '2026-12-28', b = '2026-12-29', c = '2027-01-04';
const replies = [], timers = new Map(), events = [];
let timer = 0;
const env = vm.createContext({
  API: '', AbortController, Event, live: true, curV:'plop',
  document:{hidden:false, dispatchEvent: event => events.push(event.type)},
  dayKey: d => [d.getFullYear(), String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-'),
  setTimeout(fn, ms){ timers.set(++timer, {fn, ms}); return timer; },
  clearTimeout(id){ timers.delete(id); },
  fetch(url, {signal}){
    return new Promise(resolve => replies.push({url, signal, send: json => resolve({ok:true, json:async()=>json})}));
  }
});
vm.runInContext(helpers+'\n'+src,env);
env.calNeed();
assert.equal(replies.length,0);
env.calNeed(a);
env.calNeed(b);
assert.equal(replies.length,1);
assert.equal(replies[0].url, '/days?from=2026-12-21&to=2027-01-24');
replies[0].send({days:[{day:a}]});
await flush();
assert.equal(replies[1].url, '/today?day='+b);
env.calNeed(c);
assert.equal(replies[1].signal.aborted,true);
replies[2].send({days:[{day:c},{day:b,agents:['new']}]});
await flush();
replies[1].send({day:b,agents:['late']});
await flush();
assert.equal(env.DAYS[b].agents[0], 'new');
assert.deepEqual(events,['plop:calendar-loaded']);
console.log('OK coalesce, year boundary, abort and late reply');
const missing='2027-01-05';
env.calNeed(missing);
assert.equal(replies[3].url, '/today?day='+missing);
replies[3].send({day:c});
await flush();
assert.equal(env.DAYS[missing],undefined);
assert(env.calFailed[missing]>Date.now());
for(let i=0;i<50;i++)env.calNeed(missing);
assert.equal(replies.length,4);
console.log('OK missing date, invalid fallback and retry delay');
for(let i=0;i<=6;i++){
  env.calNeed(missing,true);
  assert.equal(replies.length,5+i);
  replies.at(-1).send({days:[{day:missing}],filling:true});
  await flush();
  assert.equal(timers.size,i===6?0:1);
  for(const [id,t] of timers){
    assert.equal(t.ms,2500);
    timers.delete(id); t.fn();
  }
}
assert.equal(env.calFailed[missing],undefined);
assert.equal(events.filter(e=>e==='plop:calendar-retry').length,6);
assert.equal(env.calPending,null);
console.log('OK successful retry, one timer, six follow-ups at most');

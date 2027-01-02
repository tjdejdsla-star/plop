// 플롭 일 2182: 웹 홈의 "N개 더"를 한 번 눌러 남은 일 이름이 보여야 한다.
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const page = fs.readFileSync(path.join(__dirname, '../web/page.html'), 'utf8');
const from = page.indexOf('function sheetRest(){');
const to = page.indexOf('function sheetRefresh(', from);
const key = page.indexOf('function grpKey('), rows = page.indexOf('function grpRows(', key);
assert(from >= 0 && to > from && key >= 0 && rows > key, '남은 일 목록을 찾지 못했어요');
const source = page.slice(key, rows) + page.slice(from, to);

function el(tag, cls, text) {
  return {
    cls: cls || '', textContent: text || '', kids: [], attrs: {}, style: {}, events: {},
    classList: { add() {}, toggle() {} },
    setAttribute(k, v) { this.attrs[k] = v; },
    addEventListener(k, fn) { this.events[k] = fn; },
    append(...c) { this.kids.push(...c); }, appendChild(c) { this.kids.push(c); },
  };
}

function press(jobs, openJob = null) {
  const body = el('div'), hint = el('button'), kicker = el('p'), title = el('h3'), selected = [];
  const ctx = {
    allJobs: [{step: 2}, ...jobs], live: true, paused: false, D: {done: []},
    rest: jobs, openJob, GROUP_OTHER: '그 밖의 일', h: el, sfx() {}, sheetJob(j) { selected.push(j); },
    document: { getElementById(id) { assert.strictEqual(id, 'hint'); return hint; } },
    sheetOpen(fn) { fn(kicker, title, body); },
    requestAnimationFrame(fn) { fn(); },
  };
  vm.runInNewContext(source, ctx);
  hint.events.click();
  function find(cls, parent = body) {
    return parent.kids.flatMap(k => k.cls === cls ? [k] : find(cls, k));
  }
  function update(next, paused = false, done = []) {
    ctx.allJobs = [{step: 2}, ...next];
    ctx.paused = paused;
    ctx.D.done = done;
    ctx.shRestUpdate();
  }
  return {title, kicker, selected, heads: find('wq-g'), folds: find('wq-fold'), find, update};
}

const jobs = (n, groups) => Array.from({ length: n }, (_, i) => ({ title: '일' + i, topic: '묶음' + (i % groups) }));

assert.strictEqual(press([]).title.textContent, '');
assert.strictEqual(press(jobs(1, 1), {}).title.textContent, '');
const running = {id: 1, title: '작품 정리', status: 'running', step: 2};
const queued = {id: 2, title: '안내문 쓰기', status: 'queued', wait_why: '앞선 일이 끝나면 시작'};
const statuses = sheet => sheet.find('wq-j').map(r => r.kids[0].textContent);
for (const [job, heading, description] of [
  [running, '지금 하는 일', '진행 중'],
  [{...running, wait_why: '이전 사유'}, '지금 하는 일', '진행 중'],
  [queued, '기다리는 일', queued.wait_why],
  [{status: 'queued', step: 2}, '기다리는 일', '대기 중이에요'],
  [{...running, waiting: true}, '확인할 일', '확인 기다림'],
  [{...running, failed: true, waiting: true}, '멈춘 일', '멈췄어요'],
  [{status: 'failed'}, '멈춘 일', '멈췄어요'],
  [{status: 'planning'}, '준비 중인 일', '계획을 세우는 중'],
  [{status: 'done'}, '끝난 일', '끝남'],
  [{step: 2}, '지금 하는 일', '진행 중'],
  [{step: 0}, '기다리는 일', '대기 중이에요'],
]) {
  const sheet = press([job]);
  assert.strictEqual(sheet.title.textContent, heading + ' 1개');
  assert.deepStrictEqual(statuses(sheet), [description]);
  assert.strictEqual(sheet.kicker.textContent, '');
}
const changing = press([running, queued]);
assert.strictEqual(changing.title.textContent, '맡긴 일 2개');
assert.deepStrictEqual(statuses(changing), ['진행 중', queued.wait_why]);
changing.heads[0].onclick();
const started = {...queued, status: 'running'};
changing.update([started, running]);
assert.strictEqual(changing.folds[0].inert, true);
assert.strictEqual(changing.title.textContent, '지금 하는 일 2개');
assert.deepStrictEqual(statuses(changing), ['진행 중', '진행 중']);
// 새 일 받기를 멈춰도 진행 중인 일과 박자는 유지된다. 두 일을 직접 멈춘 경우만 멈춤으로 표시한다.
changing.update([started, running], true);
assert.strictEqual(changing.title.textContent, '지금 하는 일 2개');
assert.deepStrictEqual(statuses(changing), ['진행 중', '진행 중']);
changing.update([{...started, held:true}, {...running, status:'paused'}]);
assert.strictEqual(changing.title.textContent, '잠깐 멈춘 일 2개');
assert.deepStrictEqual(statuses(changing), ['잠깐 멈춤', '잠깐 멈춤']);
changing.update([started], false, [{id: running.id}]);
assert.deepStrictEqual(statuses(changing), ['끝남', '진행 중']);
changing.heads[0].onclick();
changing.find('wq-j')[1].onclick();
assert.strictEqual(changing.selected[0], started);
// 새로 나눈 일은 본체의 목록에 번호가 들어오기 전에도 먼저 보인다.
const incoming = press([{id: 3, step: 0}]);
incoming.update([running]);
assert.deepStrictEqual(statuses(incoming), ['대기 중이에요']);
incoming.update([running, {...running, id: 3}]);
assert.deepStrictEqual(statuses(incoming), ['진행 중']);
for (const [n, groups] of [[1,1],[4,3],[12,2],[13,2],[13,1],[13,13],[41,3],[200,1]]) {
  const input = jobs(n, groups), sheet = press(input);
  const expected = Array.from({length: groups}, (_, i) => input.filter((_, j) => j % groups === i)).flat();
  assert.strictEqual(sheet.title.textContent, '기다리는 일 ' + n + '개');
  const names = () => sheet.find('wq-j').map(r => r.textContent);
  assert.deepStrictEqual(names(), expected.map(j => j.title), n + '개, ' + groups + '묶음');
  assert.strictEqual(sheet.find('wq-m').length, 0);
  assert.strictEqual(sheet.heads.length, groups);
  assert.strictEqual(sheet.find('wq-group').length, groups);
  assert.ok(sheet.folds.every(f => !f.inert));
  assert.ok(sheet.heads.every(g => g.attrs['aria-expanded'] === 'true'));
  sheet.heads[0].onclick();
  assert.strictEqual(sheet.heads[0].attrs['aria-expanded'], 'false');
  assert.strictEqual(sheet.folds[0].inert, true);
  assert.ok(sheet.folds.slice(1).every(f => !f.inert));
  assert.ok(sheet.heads.slice(1).every(g => g.attrs['aria-expanded'] === 'true'));
  sheet.heads[0].onclick();
  assert.ok(sheet.heads.every(g => g.attrs['aria-expanded'] === 'true'));
  assert.ok(sheet.folds.every(f => !f.inert));
  assert.deepStrictEqual(names(), expected.map(j => j.title));
  assert.strictEqual(sheet.selected.length, 0);
  sheet.find('wq-j').at(-1).onclick();
  assert.deepStrictEqual(sheet.selected, [expected.at(-1)]);
}
const mixed = press([{topic: ' 전시 ', full: '긴 제목', title: '긴…'}, {raw: '이름 없음'}, {topic: '전시', title: '다음 일'}]);
assert.deepStrictEqual(mixed.heads.map(g => g.kids[1].textContent), ['전시', '그 밖의 일']);
assert.deepStrictEqual(mixed.find('wq-j').map(r => r.textContent), ['긴 제목', '다음 일', '이름 없음']);

console.log('홈에서 남은 일 펼치기, 묶음 접고 다시 열기, 마지막 일 선택 통과');

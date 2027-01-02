// 설정 › PC › 최근 삭제된 항목: 되살리기, 완전히 지우기, 모두 지우기. 스레드·프로젝트·메모·내 기능 하나씩.
import { open, s3, said } from '../settings.mjs';

export const title = '최근 삭제된 항목';
const BIN = ['threads', 'projects', 'memos', 'addons'];

export async function run(t) {
  await t.start();
  await empty(t);
  await restore(t);
  await purge(t);
  await purgeAll(t);
}

async function bin(t) {
  await open(t, 'mac');
  await t.press(s3('tropen'));
  await t.sees('#wdS .s3h:text-is("최근 삭제된 항목")');
}

const left = async t => { const d = await t.get('/trash'); return BIN.reduce((n, k) => n + d[k].length, 0); };

/// 갈래마다 하나씩 만들어 지운다. 줄마다 이름, 단추가 부르는 값, 제자리에 있는지 묻는 법.
async function thrown(t, word) {
  const line = await t.give(`${word} 스레드`);
  const project = (await t.post('/projects', { name: `${word}집` })).project.name;
  const inside = await t.give(`${word}집에서 할 일`, { project });
  const memo = (await t.post('/memos', { text: `${word} 메모` })).item.id;
  const addon = (await t.post('/addons', { name: `${word} 기능`, prompt: '책 하나를 골라 줘요' })).addon.id;
  const threads = id => async () => (await t.threads()).some(l => l.id === id);
  const all = [
    { k: 'thread', v: line.id, name: line.title, here: threads(line.id) },
    { k: 'project', v: project, name: project, here: async () => (await t.get('/desktop')).projects.some(p => p.name === project) && threads(inside.id)() },
    { k: 'memo', v: memo, name: `${word} 메모`, here: async () => (await t.get('/memos')).items.some(m => m.id === memo) },
    { k: 'addon', v: addon, name: `${word} 기능`, here: async () => (await t.get('/addons')).addons.some(a => a.id === addon) },
  ];
  for (const d of all) if (!(await d.here())) throw Error(`만든 것이 없어요: ${d.name}`);
  await t.post(`/threads/${line.id}/delete`, {});
  await t.post('/projects/delete', { name: project });
  await t.post(`/memos/${memo}/delete`, {});
  await t.post(`/addons/${addon}/delete`, {});
  for (const d of all) if (await d.here()) throw Error(`지웠는데 남아 있어요: ${d.name}`);
  return all;
}

async function empty(t) {
  await t.check('비었을 때: 지운 것이 없다고 말하고, 뒤로 누르면 PC 로 돌아옴', async () => {
    await bin(t);
    await t.sees(/지운 것이 없어요/);
    if (await t.count(s3('trall'))) throw Error('지울 것이 없는데 "모두 지우기"가 있어요');
    await t.press(s3('trback'));
    await t.sees(`#wdS .s3h:text-is("${process.platform === 'darwin' ? 'Mac' : 'PC'}")`);
  });
}

async function restore(t) {
  await t.check('되살리기: 스레드·프로젝트·메모·내 기능이 남은 날과 함께 보이고, 누르면 제자리로 돌아옴', async () => {
    const all = await thrown(t, '되살릴');
    await bin(t);
    for (const d of all) {
      const line = `#wdS .s3r:has([data-s3=trres][data-k="${d.k}"][data-v="${d.v}"])`;
      const says = await t.text(line);
      if (!says.includes(d.name) || !/\d+일 남음/.test(says)) throw Error(`줄의 글이 맞지 않아요: ${says}`);
      await t.press(s3('trres', { k: d.k, v: d.v }));
      await said(t, /되돌렸어요/);
      await t.gone(line);
      await t.until(d.here, `되살렸는데 제자리에 없어요: ${d.name}`);
    }
    await t.sees(/지운 것이 없어요/);
  }, { seconds: 90 });
}

async function purge(t) {
  await t.check('완전히 지우기: 한 번 묻고, 취소하면 그대로, 지우기를 누르면 그것만 사라짐', async () => {
    const all = await thrown(t, '없앨');
    await bin(t);
    for (const d of all) {
      const was = await left(t);
      const ask = s3('trpurge', { k: d.k, v: d.v });
      await t.press(ask);
      await t.sees(/완전히 삭제하면 복원할 수 없어요/);
      await t.press(s3('trno'));
      await t.sees(ask);
      if (await left(t) !== was) throw Error(`취소했는데 지워졌어요: ${d.name}`);
      await t.press(ask);
      await t.press(s3('trok'));
      await said(t, /완전히 지웠어요/);
      await t.gone(ask);
      await t.same(() => left(t), was - 1, `하나만 지워지지 않았어요: ${d.name}`);
      if (await d.here()) throw Error(`완전히 지웠는데 돌아왔어요: ${d.name}`);
    }
  }, { seconds: 90 });
}

async function purgeAll(t) {
  await t.check('모두 지우기: 한 번 묻고, 취소하면 그대로, 누르면 휴지통이 빔', async () => {
    await thrown(t, '모두');
    const was = await left(t);
    await bin(t);
    await t.press(s3('trall'));
    await t.press(s3('trno'));
    await t.sees(s3('trall'));
    if (await left(t) !== was) throw Error('취소했는데 지워졌어요');
    await t.press(s3('trall'));
    await t.press(s3('trok'));
    await said(t, /완전히 지웠어요/);
    await t.sees(/지운 것이 없어요/);
    if (await left(t)) throw Error('모두 지웠는데 남은 것이 있어요');
  }, { seconds: 90 });
}

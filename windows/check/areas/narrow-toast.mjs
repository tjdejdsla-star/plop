// 좁은 창의 알림 줄에 달린 단추: 대화로 바꾸기, 일로 맡기기, 아이폰 잇기, 결과 보기.
import { nap } from '../hand.mjs';
import { goTab, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 알림 줄의 단추';
export const size = SMALL;

const BOX = '#ta', LINE = '#toast.on';
const said = (t, words) => t.until(async () => (await t.state()).talk.some(m => m.role !== 'me' && m.text?.includes(words)), `답이 오지 않아요: ${words}`, 30);
const ask = async (t, text) => {
  await goTab(t, 'plop');
  await t.write(BOX, text);
  await t.keys('Enter');
};
const press = async (t, name, seconds = 20) => {
  await t.sees(`${LINE} button:text-is("${name}")`, seconds);
  await t.press(`${LINE} button:text-is("${name}")`);
};

const MILK = { when: /우유/, plan: { title: '우유 값 알아보기' }, do: [{ wait: 20 }, { end: '요약: 우유는 삼천 원이에요.\n파일: 없음' }] };
const BREAD = { when: /빵집/, plan: { title: '빵집 찾아보기' }, do: [{ wait: 12 }, { end: '요약: 가까운 빵집은 둘이에요.\n파일: 없음' }] };
const TIME = { when: /몇 시/, talk: '낮 세 시쯤이에요.' };
/// 답은 했지만 해 둘 일이 남은 말. words 는 남았는지 묻는 plop 에게 하는 답이다.
const SIGN = { when: /간판/, talk: '밝은 색이 잘 보여요.', words: '3. 판정: 네', plan: { title: '간판 색 바꾸기' }, do: [{ wait: 2 }, { end: '요약: 노란색으로 바꿨어요.\n파일: 없음' }] };

/// 뜨고 걷힌 알림을 차례대로 적어 둔다. 한 번뿐인 알림을 놓치면 이것으로 까닭을 찾는다.
const keep = t => t.page.evaluate(() => {
  const all = window.plopNotes = [], from = performance.now(), roots = [document, ...[...document.querySelectorAll('*')].flatMap(e => e.shadowRoot || [])];
  for (const [i, line] of roots.flatMap(r => [...r.querySelectorAll('#toast')]).entries()) {
    let was = '';
    new MutationObserver(() => {
      const now = line.classList.contains('on') ? line.textContent : '';
      if (now !== was) all.push(`${((performance.now() - from) / 1000).toFixed(1)}초 ${i}번 ${(was = now) || '걷힘'}`);
    }).observe(line, { attributes: true, childList: true });
  }
});
const story = async t => {
  const s = await t.state();
  return JSON.stringify([await t.page.evaluate(() => window.plopNotes), s.firstrun?.todo, s.done?.map(d => [d.id, d.title, d.took]), s.jobs?.map(j => [j.id, j.status])]);
};

export async function run(t) {
  await t.start();
  await keep(t);
  await t.check('대화로 바꾸기: 맡겨진 일을 거두고 말로 답함', async () => {
    t.acts([MILK]);
    await ask(t, '우유 값 알아봐 줘');
    await t.sees(`${LINE} button:text-is("대화로 바꾸기")`, 30);
    t.acts([{ ...MILK, talk: '한 병에 삼천 원쯤이에요.' }]);
    await press(t, '대화로 바꾸기');
    await said(t, '삼천 원쯤이에요');
    await t.until(async () => !(await t.threads()).some(l => l.phase === 'run'), '바꿨는데 일이 아직 돌아요', 15);
  });
  await t.check('일로 맡기기: 물음에는 권하지 않고, 해 둘 일이 남은 말에 답했을 때만 권함. 누르면 맡겨짐', async () => {
    t.acts([TIME, SIGN]);
    await ask(t, '몇 시에 가면 좋을까?');
    await said(t, '낮 세 시쯤');
    await nap(3000);
    if (await t.count(`${LINE} button:text-is("일로 맡기기")`)) throw Error('답으로 끝난 말에도 권해요');
    await ask(t, '간판 색을 바꿔 줘');
    await press(t, '일로 맡기기', 30);
  });
  await t.check('그 일이 스레드가 되어 끝나면 한 번 나오는 아이폰 잇기: 누르면 폰을 잇는 창이 열림', async () => {
    await press(t, '잇기', 40).catch(async e => { throw Error(e.message + ' ' + await story(t)); });   // 아홉 초만 떠 있으니 일이 끝났는지 따로 묻기 앞에 먼저 기다린다
    await t.sees(/iPhone|아이폰/);
    await t.keys('Escape');
    await t.until(async () => (await t.threads()).some(l => l.title === '간판 색 바꾸기' && l.phase === 'new'), '맡긴 일이 끝나지 않았어요', 10);
  });
  await t.check('연결이 끊긴 사이 여럿이 끝나면: 몇 개인지 알리고, 보기를 누르면 끝난 일이 보임', async () => {
    t.acts([{ when: /화분/, plan: { title: '화분 이름 짓기' }, do: [{ end: '요약: 초록이가 좋아요.\n파일: 없음' }] }, { when: /책상/, plan: { title: '책상 정리 순서' }, do: [{ end: '요약: 서랍부터 비워요.\n파일: 없음' }] }]);
    await goTab(t, 'plop');
    await t.page.context().setOffline(true);
    try {
      await t.give('화분 이름 지어 줘');
      await t.give('책상 정리 순서 써 줘');
      await t.press('#offp [data-off=retry]');
      for (const shut of [() => t.keys('Escape'), () => t.press('#off-info >> text=닫기')]) {
        await t.press('#offp [data-off=why]');
        await t.sees('#off-info[open]');
        await shut();
        await t.gone('#off-info[open]');
      }
    } finally {
      await t.page.context().setOffline(false);
    }
    await press(t, '보기');
    await t.sees(/화분 이름 짓기/);
  }, { seconds: 60, fine: /ERR_INTERNET_DISCONNECTED|Failed to fetch/ });
  await t.check('결과 보기: 끝났다는 알림에서 누르면 그 결과가 열림', async () => {
    t.acts([BREAD]);
    await ask(t, '빵집 찾아 줘');
    await press(t, '결과 보기', 40);
    await t.sees(/가까운 빵집은 둘이에요/);
    const fold = '#shB .sh-said > button';   // 볼 파일이 없는 결과는 AI 의 말을 처음부터 펼쳐 둔다
    for (const name of ['접기', 'AI 가 남긴 말 보기', '접기']) await t.press(`${fold} >> text=${name}`);
    await t.press('#shB >> text=AI 바꿔 다시 하기');
    await t.sees('#shF >> text=이 설정으로 다시 하기');
    await t.press('#shF >> text=닫기');
  }, { seconds: 90 });
}

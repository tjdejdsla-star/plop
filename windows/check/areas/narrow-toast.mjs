// 좁은 창의 알림 줄에 달린 단추: 대화로 바꾸기, 일로 맡기기, 아이폰 잇기, 결과 보기.
import { does, nap } from '../hand.mjs';
import { goTab, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 알림 줄의 단추';
export const size = SMALL;

const BOX = '#ta', LINE = '#toast.on';
// 다 된 답만 답으로 친다. 찾아 달라는 말에 찾지 않고 답하면 plop 이 그 답을 거두고 다시 시켜서, 먼저 보인 글에 넘어가면 다음 대본이 그 두 번째 부름에 쓰인다
// 답이 온 조금 뒤에 대화가 펼쳐지며 아래 줄을 덮으므로, 펼쳐진 것까지 보고 넘어간다
const said = async (t, words) => {
  await t.until(async () => (await t.state()).talk.some(m => m.role !== 'me' && m.done && m.text?.includes(words)), `답이 오지 않아요: ${words}`, 30);
  await t.sees('#talk.on');
};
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

export async function run(t) {
  await t.start();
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
    await press(t, '잇기', 40);   // 아홉 초만 떠 있으니 일이 끝났는지 따로 묻기 앞에 먼저 기다린다
    await t.sees(/iPhone|아이폰/);
    await t.keys('Escape');
    await t.until(async () => (await t.threads()).some(l => l.title === '간판 색 바꾸기' && l.phase === 'new'), '맡긴 일이 끝나지 않았어요', 10);
  });
  await t.check('연결이 끊긴 사이 여럿이 끝나면: 몇 개인지 알리고, 보기를 누르면 끝난 일이 보임', async () => {
    t.acts([{ when: /화분/, plan: { title: '화분 이름 짓기' }, do: [{ end: '요약: 초록이가 좋아요.\n파일: 없음' }] }, { when: /책상/, plan: { title: '책상 정리 순서' }, do: [{ end: '요약: 서랍부터 비워요.\n파일: 없음' }] }]);
    await goTab(t, 'plop');
    await t.page.context().setOffline(true);
    try {
      // 화면만 끊긴 동안 서로 다른 두 일을 먼저 맡긴다. 둘 다 끝난 것을 확인한 뒤에만 연결한다.
      const before = new Set((await t.threads()).map(row => row.id));
      for (const text of ['화분 이름 지어 줘', '책상 정리 순서 써 줘']) {
        await t.post('/capture', { text, from: 'windows' });
      }
      await t.until(async () => {
        const fresh = (await t.threads()).filter(row => !before.has(row.id) && row.phase === 'new');
        return ['화분 이름 짓기', '책상 정리 순서'].every(title => fresh.some(row => row.title === title));
      }, '연결을 복구하기 전에 새 결과가 두 개 다 오지 않았어요', 40);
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
    await t.sees(`${LINE} >> text=끝난 일 2개가 있어요`, 20);
    await press(t, '보기');
    await t.sees(/화분 이름 짓기/);
    await t.sees(/책상 정리 순서/);
  }, { seconds: 60, fine: /ERR_INTERNET_DISCONNECTED|Failed to fetch/ });
  await t.check('결과 보기: 끝났다는 알림에서 누르면 그 결과가 열림', async () => {
    t.acts([BREAD]);
    await ask(t, '빵집 찾아 줘');
    await press(t, '결과 보기', 40);
    await t.sees(/가까운 빵집은 둘이에요/);
    const fold = '#shB .sh-said > button';   // 볼 파일이 없는 결과는 AI 의 말을 처음부터 펼쳐 둔다
    for (const name of ['접기', 'AI 가 남긴 말 보기', '접기']) await t.press(`${fold} >> text=${name}`);
    await t.press('#shB >> text=AI 바꿔 다시 하기');
    const go = '#layer .recast ' + does('recast-go');
    await t.sees(go);
    await t.keys('Escape');
    await t.gone(go);
    await t.sees('#shB >> text=가까운 빵집은 둘이에요');
    await t.press('#shB >> text=AI 바꿔 다시 하기');
    await t.press(go);
    await t.sees('text=다시 시작해요');
    await t.gone('#layer .recast');
  }, { seconds: 90 });
}

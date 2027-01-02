// 사용 한도: 닿았을 때 뜨는 말, 언제 이어 하는지, 풀리면 저절로 이어지는지, 다른 모델이 대신한 일의 다시 하기.
import { does } from '../hand.mjs';

export const title = '사용 한도';

/// 풀리기까지. 느린 컴퓨터에서도 사용량을 열어 볼 때까지는 차 있어야 한다. 몸통은 풀린다는 때보다 1분 더 쉰다
const FULL = 12, REST = FULL + 61;
const WAITS = /한도가 풀리면 시작 · 오[전후] \d+:\d\d쯤/;

export async function run(t) {
  await t.start();
  t.acts([
    { when: '사용 한도 때문에 멈췄던', do: [{ end: '요약: 이어서 끝냈어요.\n파일: 없음' }] },
    { when: '긴 보고서', plan: { title: '긴 보고서 쓰기' }, do: [{ say: '자료를 모으고 있어요' }, { limit: FULL }] },
  ]);
  let row;
  await t.check('한도에 닿으면: 언제까지 쉬는지 알림이 뜨고, 보기를 누르면 사용량이 열림', async () => {
    row = await t.give('긴 보고서 써 줘', { want: 'run' });
    await t.sees('#toast >> text=/사용 한도에 도달해 오[전후] \\d+:\\d\\d쯤까지 대기해요/', 20);
    await t.press('#toast button');
    await t.sees('.s3h >> text=사용량');
    await t.sees(/100%/, 20);
    await t.keys('Escape');
  });
  await t.check('쉬는 동안: 홈의 줄과 작업실이 왜 쉬고 언제 이어 하는지 말함', async () => {
    await t.sees(t.page.locator('#home-flow').getByText(WAITS));
    await t.press(`#home-flow [data-do=thread][data-id="${row.id}"]`);
    await t.sees(t.page.locator('#messages').getByText(/AI 사용 한도.+오[전후] \d+:\d\d쯤 한도가 풀리면 자동으로 시작할게요/));
  });
  await t.check('쉬는 동안: 검토 창이 영어로 된 한도 안내를 결과처럼 보이지 않음', async () => {
    if (await t.count(/hit your/)) throw Error('영어로 된 한도 안내가 보여요');
    const { result_text } = (await t.get('/jobs/' + (await t.get('/threads/' + row.id)).items.find(i => i.kind === 'job').id)).job;
    if (/hit your/.test(result_text || '')) throw Error('한도 안내가 결과로 남았어요: ' + result_text);
  });
  await t.check('한도가 풀리면: 누르지 않아도 이어서 끝냄', async () => {
    // 그 스레드를 열어 둔 채라 끝나자마자 본 것(done)이 되기도 한다
    const over = async () => (await t.threads()).find(l => l.id === row.id && ['new', 'done'].includes(l.phase));
    const { sub } = await t.until(over, '이어서 끝내지 않아요', REST + 30);
    if (!sub.includes('이어서 끝냈어요')) throw Error('이어서 한 결과가 아니에요: ' + sub);
  }, { seconds: REST + 40 });
  t.cannot('한도에 닿았을 때 다른 AI 로 넘기기', '점검하는 컴퓨터에는 AI 노릇을 하는 Claude 하나뿐이에요. 넘기는 것은 core 의 시험(work::tests)이 봐요');
}

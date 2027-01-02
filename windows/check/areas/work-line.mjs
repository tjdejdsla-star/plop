// 차례를 기다리는 일: 한 번에 하나만 돌게 하고, 줄에 선 일을 다른 데서(폰처럼) 멈추고 이어 한다.
import { does } from '../hand.mjs';

export const title = '작업실: 줄에 선 일';
const GO = '.thread-line .rc-step >> text=이어서 하기';
const SLOW = [{ wait: 60 }, { end: '요약: 다 했어요.\n파일: 없음' }];

export async function run(t) {
  await t.start({ config: { parallel: 1 } });
  await t.check('줄에 선 일을 다른 데서 이어 하고 멈추면: 보고 있는 카드가 바로 따라 바뀜', async () => {
    t.acts([{ when: '앞의 일', plan: { title: '앞의 일' }, do: SLOW }, { when: '뒤의 일', plan: { title: '뒤의 일' }, do: SLOW }]);
    const row = await t.give('앞의 일 해 줘', { want: 'run' }), named = async (name, status) => (await t.state()).jobs.find(j => j.title === name && j.status === status);
    const { id } = await t.until(() => named('앞의 일', 'running'), '일이 시작되지 않아요', 20), turn = how => t.post(`/jobs/${id}/${how}`, {});
    await t.press(does('thread', { id: row.id }));
    await t.press('.thread-line .line-main');
    await t.press('.thread-line [data-line=close]');
    await t.gone('.thread-line .rc-step');
    await t.press('.thread-line .line-main');
    // 대화의 단계가 옛 상태로 와도 멈추기와 이어 하기가 같은 일에 닿아야 한다.
    const url = '/threads/' + row.id + '?steps=3&cards=3', snapshot = await t.get(url);
    const still = r => r.fulfill({ json: snapshot });
    await t.page.route('**' + url, still);
    try {
      await t.press('.thread-line [data-line^="pause:"]');
      await t.until(async () => !await named('앞의 일', 'running'), '멈춘 일이 계속 실행돼요');
      await t.press('.thread-line [data-line^="resume:"]');
      await t.until(() => named('앞의 일', 'running'), '멈춘 일을 이어 하지 않아요', 20);
    } finally {
      await t.page.unroute('**' + url, still);
    }
    await turn('pause');
    await t.sees(GO);
    await t.post('/capture', { text: '뒤의 일 해 줘', from: 'windows' });
    await t.until(() => named('뒤의 일', 'running'), '자리가 비었는데 다음 일이 시작되지 않아요', 20);
    for (let n = 0; n < 2; n++) {   // 상태는 내내 "기다림" 이라 멈춤만으로 알아차려야 한다
      await turn('resume');
      await t.gone(GO);
      await turn('pause');
      await t.sees(GO);
    }
  });
}

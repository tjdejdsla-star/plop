// 설정 › 알림: 무엇을 언제 알릴지, 조용한 시간, 소리, 가리기, 시험 알림, 다른 앱에서 시작한 일.
import { chosen, each, flip, more, open, pick, row, toggle } from '../settings.mjs';

export const title = '설정 › 알림';
const WHEN = [['PC 안 쓸 때', 'away'], ['항상', 'always'], ['끔', 'off']];

export async function run(t) {
  await t.start();
  const kept = async key => (await t.state()).notice[key];
  const show = async () => { await t.reload(); await open(t, 'noti'); };

  for (const [name, key] of [['끝난 일', 'done'], ['새 소식', 'news'], ['멈춘 일', 'problem']]) {
    await t.check(`${name}: PC 안 쓸 때, 항상, 끔을 고르면 그대로 저장되고 다른 줄은 바뀌지 않음`, async () => {
      await show();
      const others = ['done', 'news', 'problem'].filter(k => k !== key), before = JSON.stringify(await Promise.all(others.map(kept)));
      await each(t, name, WHEN, () => kept(key));
      await t.press(pick(name, '끔'));
      await t.same(() => kept(key), 'off', '몸통의 값이 달라요');
      if (JSON.stringify(await Promise.all(others.map(kept))) !== before) throw Error(`${name} 만 바꿨는데 다른 줄도 바뀌었어요`);
      await show();
      await chosen(t, name, '끔');
      await t.press(pick(name, 'PC 안 쓸 때'));
      await t.same(() => kept(key), 'away', '몸통의 값이 달라요');
    });
  }
  await t.check('조용한 시간 넷: 고른 시간이 저장되고 다시 읽어도 그대로', async () => {
    await show();
    await each(t, '조용한 시간', [['23~7시', '23:00-07:00'], ['끔', ''], ['22~7시', '22:00-07:00'], ['0~8시', '00:00-08:00']], () => kept('span'));
    await t.press(pick('조용한 시간', '끔'));
    await t.same(() => kept('span'), '', '꺼지지 않아요');
    await show();
    await chosen(t, '조용한 시간', '끔');
    await t.press(pick('조용한 시간', '23~7시'));
    await t.same(() => kept('span'), '23:00-07:00', '되돌아오지 않아요');
  });
  await t.check('알림 소리 셋: 모두, 내 차례만, 끔이 저장되고 다시 읽어도 그대로', async () => {
    await show();
    await each(t, '알림 소리', [['모두', 'all'], ['내 차례만', 'ask'], ['끔', 'off']], () => kept('sound'));
    await t.press(pick('알림 소리', '내 차례만'));
    await t.same(() => kept('sound'), 'ask', '저장되지 않아요');
    await show();
    await chosen(t, '알림 소리', '내 차례만');
  });
  await t.check('잠금 화면에서 내용 가리기: 켜고 끄면 저장되고 다시 읽어도 그대로', async () => {
    await show();
    await flip(t, 'noti', '잠금 화면에서 내용 가리기', () => kept('hide'));
  });
  await t.check('알림의 더 보기와 다른 앱에서 시작한 일: 펼쳐서 켜고 끄고, 접힘', async () => {
    await show();
    await more(t);
    await flip(t, 'noti', '다른 앱에서 시작한 일', () => kept('outside'), () => more(t));
    await t.press('#wdS [data-s3=more]');
    await t.gone(toggle('다른 앱에서 시작한 일'));
  });
  await t.check('시험 알림: 이어 둔 폰이 없으면 까닭이 적혀 있고 눌러도 보내지 않음', async () => {
    await show();
    await t.sees(row('시험 알림') + ' >> text=아이폰을 연결하면 보낼 수 있어요');
    const asked = [];
    t.page.on('request', r => r.url().includes('/push/test') && asked.push(r.url()));
    await t.find('#wdS [data-s3=testPush]').click({ force: true });   // 흐린 단추라 사람은 눌러 보기만 한다
    await t.same(() => t.attr('#wdS [data-s3=testPush]', 'aria-disabled'), 'true', '단추가 살아 있어요');
    if (asked.length) throw Error('폰이 없는데 보내려고 했어요');
  });
  await t.check('저장이 안 되면 그 줄에 다시 골라 달라고 적히고, 다시 고르면 됨', async () => {
    await show();
    await t.page.route('**/notify/settings', r => r.fulfill({ status: 500, json: { error: '적지 못했어요' } }));
    await t.press(pick('끝난 일', '항상'));
    await t.sees(row('끝난 일') + ' >> text=저장을 확인하지 못했어요. 다시 골라 주세요');
    await chosen(t, '끝난 일', 'PC 안 쓸 때');
    await t.page.unroute('**/notify/settings');
    await t.press(pick('끝난 일', '항상'));
    await t.same(() => kept('done'), 'always', '다시 골라도 저장되지 않아요');
    await t.gone(row('끝난 일') + ' >> text=저장을 확인하지 못했어요');
  }, { fine: /500 POST \/notify\/settings/ });
}

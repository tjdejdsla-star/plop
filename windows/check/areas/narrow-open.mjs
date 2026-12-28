// 좁은 창: 알림이 가리키는 자리. 넓은 창과 같은 알림을 같은 차례로 눌러 본다.
import { PANE, SMALL } from '../narrow.mjs';
import { every } from './open.mjs';

export const title = '좁은 창: 알림에서 열기';
export const size = SMALL;

const NARROW = {
  thread: `${PANE} .ph b >> text=우유 값 알아보기`, ask: `${PANE} >> text=프로그램을 설치해도 될까요?`, found: `${PANE} >> text=비 오는 날 텐트 치기`,
  cards: `${PANE} .pg.inbox`, projects: '.wtabs [data-act=page][data-v=projects][aria-current=page]',
};

export async function run(t) {
  await every(t, NARROW);
  await t.check('프로젝트에서 바깥 AI의 물음을 누르면 그 물음으로 감', async () => {
    const fold = '.pjh:not([data-pj]) .pjcv';
    if (await t.attr(fold, 'aria-expanded') !== 'true') await t.press(fold);
    await t.press('[data-act=pjmsg]:has-text("몇 시에 쓸까요?")');
    await t.sees(NARROW.cards + ' .tc >> text=몇 시에 쓸까요?');
  });
}

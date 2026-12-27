// 좁은 창: 대화가 서는 자리. 살피는 것은 ../landing.mjs
import { landings } from '../landing.mjs';
import { openTalk, PANE, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 대화를 열 때의 자리';
export const size = SMALL;

export async function run(t) {
  await t.start();
  await landings(t, {
    open: name => openTalk(t, name),
    async send(text) { await t.write(`${PANE} [data-in^="th:"]`, text); await t.keys('Enter'); },
    scroll: `${PANE} .th-bd`, down: '.thread-latest',
  });
}

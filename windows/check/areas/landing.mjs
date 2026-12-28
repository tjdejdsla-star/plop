// 스레드 화면이 서는 자리. 살피는 것은 ../landing.mjs
import { does } from '../hand.mjs';
import { landings } from '../landing.mjs';

export const title = '작업실: 스레드를 열 때의 자리';

export async function run(t) {
  await t.start();
  await landings(t, {
    async open(name) {
      if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
      await t.press(`#tree .leaf:has-text("${name}")`);
      await t.same(() => t.text('#messages h1'), name, '그 스레드가 열리지 않아요');
    },
    async send(text) { await t.write('#entry', text); await t.press(does('send')); },
    scroll: '#log', down: '.jump',
  });
}

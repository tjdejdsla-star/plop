// 홈: 물방울, 한 줄 쓰는 칸과 그 단추들, 처음 해 볼 것, 확인할 것.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does, nap } from '../hand.mjs';

export const title = '홈';
const LINE = '제주 2박 3일 가족 여행 일정 짜 줘';

export async function run(t) {
  await t.start({ tour: true });
  await tour(t);
  await sending(t);
}

/// 처음 한 번 저절로 나오는 안내.
async function tour(t) {
  await t.check('처음 안내: 예시로 해 보기를 누르면 칸이 채워지고 보내기를 가리킴', async () => {
    await t.press('.plop-spot [data-k=give]');
    await t.same(() => t.page.inputValue('#entry'), '이번 주 소식 찾아서 정리해 줘', '예시가 채워지지 않아요');
    await t.sees('.plop-spot >> text=보내요');
  });
  await t.check('처음 안내: Esc 로 걷힘', async () => {
    await t.keys('Escape');
    await t.gone('.plop-spot');
    await t.write('#entry', '');
  });
}

async function sending(t) {
  await t.check('한 줄 쓰고 Enter: 일이 되고 홈에 줄이 생김', async () => {
    await t.write('#entry', LINE);
    await t.keys('Enter');
    await t.sees('#home-flow [data-do=thread]', 20);
    await t.same(() => t.page.inputValue('#entry'), '', '보낸 뒤에도 글이 남아 있어요');
    await t.phase((await t.threads())[0].id, 'new');
  });
  await t.check('Shift+Enter 는 보내지 않고 줄만 바꿈', async () => {
    await t.write('#entry', '첫 줄');
    await t.keys('Shift+Enter');
    await t.page.keyboard.type('둘째 줄');
    await t.same(() => t.page.inputValue('#entry'), '첫 줄\n둘째 줄', '줄이 바뀌지 않아요');
    await t.write('#entry', '');
  });
  await t.check('파일 첨부: 고른 파일이 붙고, x 로 빠짐', async () => {
    const file = join(t.plop.box, '메모.txt');
    writeFileSync(file, '우유 사기');
    const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press(does('attach'))]);
    await chooser.setFiles(file);
    await t.sees(/메모\.txt/);
    await t.press(does('remove-file'));
    await t.gone(/메모\.txt/);
  });
  await t.check('새 창으로 열기: 쓰던 브라우저로 같은 화면이 열림', async () => {
    await t.outside(() => t.press(does('pop')), new RegExp(`127\\.0\\.0\\.1:${t.plop.port}`));
  });
  await nap(100);
}

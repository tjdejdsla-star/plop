// 기록: 비었을 때, 날짜로 묶인 줄, 줄을 눌러 그 대화로 가기.
import { does } from '../hand.mjs';

export const title = '기록';

const ROW = '#tool-list ' + does('thread');
const say = name => ({ when: name, plan: { title: name }, do: [{ end: `${name}: 했어요.\n\n요약: ${name}: 마쳤어요.\n파일: 없음` }] });

export async function run(t) {
  await t.start();
  await t.check('아직 없을 때: 없다고 함', async () => {
    await t.press('#rail ' + does('history'));
    await t.sees(/아직 기록이 없어요/);
  });
  await t.check('맡긴 일이 새것부터 오늘 아래에 나옴', async () => {
    t.acts([say('책상 정리'), say('장보기 목록')]);
    await t.give('책상 정리 해 줘');
    await t.give('장보기 목록 해 줘');
    await t.press('#rail ' + does('history'));
    await t.sees('#tool-list h3 >> text=오늘');
    await t.same(() => t.count(ROW), 2, '줄의 수가 달라요');
    if (!(await t.text(ROW)).includes('장보기 목록')) throw Error('새것이 위에 있지 않아요: ' + await t.text(ROW));
  });
  await t.check('줄을 누르면: 그 대화가 열리고, 다른 줄을 누르면 바뀜', async () => {
    await t.press(ROW + ' >> text=책상 정리');
    await t.sees('#messages >> text=책상 정리: 마쳤어요');
    await t.press(ROW + ' >> text=장보기 목록');
    await t.sees('#messages >> text=장보기 목록: 마쳤어요');
  });
  await t.check('다시 열어도 그대로 있음', async () => {
    await t.reload();
    await t.press('#rail ' + does('history'));
    await t.same(() => t.count(ROW), 2, '다시 연 뒤 줄의 수가 달라요');
  });
}

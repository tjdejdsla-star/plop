// 연결된 AI 가 없는 PC 의 홈: 맨 위의 띠가 까닭을 말하고, 거기서 연결하러 가거나 다시 찾아 쓰기 시작한다.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export const title = '연결된 AI 가 없을 때';
const BAR = '#noaip', WORDS = '#entry';

export async function run(t) {
  const box = join(t.plop.box, 'claude-home');   // 로그인하지 않은 Claude Code 의 자리(acted.py)
  await t.start({ env: { CLAUDE_CONFIG_DIR: box } });
  await t.check('띠가 까닭을 말하고 적는 칸은 잠김. 지금 다시 찾기를 눌러도 없으면 어떻게 하면 되는지 말함', async () => {
    await t.sees(BAR, 30);
    await t.sees(/연결된 AI 가 없어요/);
    const locked = async () => !(await t.find(WORDS).isEnabled()) && (await t.attr(WORDS, 'placeholder')) === 'AI 를 연결하면 쓸 수 있어요';
    await t.until(locked, '띠가 뜬 뒤에도 적는 칸이 그대로예요');
    await t.press(`${BAR} [data-na=scan]`);
    await t.sees(/설치하고 로그인한 뒤 다시 찾아 주세요/, 30);
    await t.sees(BAR);
  });
  await t.check('AI 연결하기: 처음 안내의 AI 장으로 가고, 돌아오면 홈', async () => {
    await t.press(`${BAR} [data-na=open]`);
    await t.sees('#su[data-step=ai]');
    await t.page.goBack();
    await t.sees(BAR, 30);
  });
  await t.check('로그인한 뒤 지금 다시 찾기: 띠가 걷히고, 맡기면 일함', async () => {
    mkdirSync(box, { recursive: true });
    writeFileSync(join(box, 'signed'), '');
    await t.press(`${BAR} [data-na=scan]`);
    await t.gone(BAR, 30);
    await t.until(() => t.find(WORDS).isEnabled(), '적는 칸이 풀리지 않아요', 3);
    await t.write(WORDS, '제주 일정 짜 줘');
    await t.keys('Enter');
    await t.heard('제주 일정');
  });
}

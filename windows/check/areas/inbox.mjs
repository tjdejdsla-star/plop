// 내 차례: 비었을 때, 고르는 카드에 답하기(보기, 직접 적기), 멈춘 일 다시 하기.
import { does } from '../hand.mjs';
import { HOME, ended, home, need, nothingLeft } from './asks.mjs';

export const title = '내 차례와 고르는 카드';

const CHOICE = {
  q: '로그인 버튼을 어디에 둘까요', rec: 0, why: '자주 쓰는 사람은 오른쪽 위가 빨라요',
  options: [{ label: '오른쪽 위', does: '늘 보여요' }, { label: '계정 화면', does: '한 번 더 눌러요' }],
};

export async function run(t) {
  await t.start();
  await t.check('답할 것이 없을 때: 다 확인했다고 함', async () => {
    await t.press('#rail ' + does('inbox'));
    await t.sees(/다 확인했어요/);
  });
  await choosing(t);
  await wanted(t);
  await stopped(t);
}

async function choosing(t) {
  t.acts([
    { when: '왼쪽 아래', do: [{ end: '요약: 왼쪽 아래에 작게 두었어요.\n파일: 없음' }] },
    { when: '로그인 화면', plan: { title: '로그인 화면 만들기' }, do: [{ choose: CHOICE, wait: 50 }, { end: '요약: {told}.\n파일: 없음' }] },
  ]);
  await t.check('고르는 카드: 보기마다 하는 일과 추천이 보이고, 고르면 그것이 AI 에게 감', async () => {
    const { id } = await t.give('로그인 화면 만들어 줘', { want: 'me' });
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.sees(need('오른쪽 위') + ' >> text=추천');
    await t.sees(need('계정 화면') + ' >> text=한 번 더 눌러요');
    await t.press(need('계정 화면'));
    await ended(t, id, '고르신 대로 할게요: 계정 화면');
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
  await t.check('보기 대신 직접 적은 답: 묻던 카드가 닫히고, 적은 대로 이어서 함', async () => {
    const { id } = await t.give('로그인 화면 다시 만들어 줘', { want: 'me' });
    await t.press(HOME + ' ' + does('decision-details'));
    await t.write(`[data-in="th:${id}"]`, '왼쪽 아래에 작게');
    await t.keys('Enter');
    await ended(t, id, '왼쪽 아래에 작게 두었어요');
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
}

/// 일하던 AI 가 결과 끝에 적어 청한 것.
async function wanted(t) {
  const card = () => t.press(HOME + ' ' + does('decision-details'));
  await t.check('AI 가 결과 끝에 청한 예약: 만들지 묻고, 만들기를 누르면 자동화에 생김', async () => {
    t.acts([{ when: '지표 정리', plan: { title: '지표 정리' }, do: [{ end: '정리했어요.\n\n요약: 지표를 정리했어요.\n파일: 없음\n예약: 매주 월요일 9시 | 지표 다시 보기' }] }]);
    const { id } = await t.give('지표 정리 해 줘', { want: 'me' });
    await card();
    await t.sees(/'지표 다시 보기' 예약을 만들까요/);
    if ((await t.get('/schedule')).schedule.some(s => s.text === '지표 다시 보기')) throw Error('묻기 전에 예약이 생겼어요');
    await t.press(need('예약 만들기'));
    await t.until(async () => (await t.get('/schedule')).schedule.some(s => s.text === '지표 다시 보기' && s.thread === id), '그 스레드의 예약이 생기지 않아요');
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
  await t.check('AI 가 결과 끝에 청한 로그인: 어디로 가는지 보이고, 나중에를 누르면 열지 않고 걷힘', async () => {
    t.acts([{ when: '깃허브 올리기', plan: { title: '깃허브 올리기' }, do: [{ end: '요약: 로그인만 남았어요.\n파일: 없음\n로그인: https://github.com/login | GitHub' }] }]);
    await t.give('깃허브 올리기 해 줘', { want: 'me' });
    await card();
    await t.sees(need('로그인 열기') + ' >> text=github.com');
    await t.press(need('나중에'));
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
}

async function stopped(t) {
  await t.check('멈춘 일: 까닭이 보이고, 다시 하기를 누르면 이어서 끝냄', async () => {
    t.acts([{ when: '창고 정리', plan: { title: '창고 정리' }, do: [{ fail: '창고 문이 잠겨 있어요' }] }]);
    const { id } = await t.give('창고 정리 해 줘', { want: 'me' });
    await t.press(HOME + ' ' + does('decision-details'));
    await t.sees(need('다시'));
    t.acts([{ when: '.', do: [{ end: '요약: 이번에는 끝냈어요.\n파일: 없음' }] }]);
    await t.press(need('다시'));
    await ended(t, id, '이번에는 끝냈어요');
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
}

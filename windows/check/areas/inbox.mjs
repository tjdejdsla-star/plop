// 내 차례: 비었을 때, 고르는 카드에 답하기(보기, 직접 적기), 멈춘 일 다시 하기, 내 차례에서 빼기.
import { WIN, does } from '../hand.mjs';
import { HOME, answer, card, choose, ended, home, nothingLeft } from './asks.mjs';

export const title = '내 차례와 고르는 카드';

const CHOICE = {
  q: '로그인 버튼을 어디에 둘까요', rec: 0, why: '자주 쓰는 사람은 오른쪽 위가 빨라요',
  options: [{ label: '오른쪽 위', does: '늘 보여요' }, { label: '계정 화면', does: '한 번 더 눌러요' }],
};

export async function run(t) {
  await t.start();
  await t.check('답할 것이 없을 때: 다 확인했다고 함', async () => {
    await t.press('#rail ' + does('inbox'));
    await t.sees(/내 차례인 일이 없어요|다 확인했어요/);
  });
  await choosing(t);
  await wanted(t);
  await signedIn(t);
  await stopped(t);
}

async function choosing(t) {
  t.acts([
    { when: '로그인 화면', plan: { title: '로그인 화면 만들기' }, do: [{ choose: CHOICE, wait: 50 }, { end: '요약: {told}.\n파일: 없음' }] },
  ]);
  await t.check('고르는 카드: 보기마다 하는 일이 보이고 추천한 것이 골라져 있으며, 다른 것을 골라 정하면 그것이 AI 에게 감', async () => {
    const { id } = await t.give('로그인 화면 만들어 줘', { want: 'me' });
    await home(t);
    await t.sees(`${HOME} [aria-checked=true]:has-text("오른쪽 위") >> text=늘 보여요`);
    await t.sees(`${HOME} [aria-checked=false]:has-text("계정 화면") >> text=한 번 더 눌러요`);
    await choose(t, HOME, '계정 화면');
    await ended(t, id, '고르신 대로 할게요: 계정 화면');
    await nothingLeft(t);
  });
  await t.check('다르게 쓰기를 눌렀다가 마음을 바꿈: 보기를 다시 고르고 확정하면 그 답만 전달됨', async () => {
    const { id } = await t.give('로그인 화면 또 만들어 줘', { want: 'me' });
    await t.press(`${HOME} ${card('write-there')}`);
    await t.sees(HOME + ' .tc-write input');
    await choose(t, HOME, '계정 화면');
    await ended(t, id, '고르신 대로 할게요: 계정 화면');
    await nothingLeft(t);
  });
  await t.check('보기 대신 직접 적은 답: 다르게 쓰기를 누르면 카드에 칸이 열리고, 적은 말이 무엇에 대한 답인지와 함께 그 일의 AI 에게 가며 새 일은 생기지 않음', async () => {
    const words = '왼쪽 아래에 작게';
    t.acts([
      { when: words, do: [{ end: `요약: ${words} 두었어요.\n파일: 없음` }] },
      { when: '로그인 화면', plan: { title: '로그인 화면 만들기' }, do: [{ end: `요약: 화면을 만들었어요.\n파일: 없음\n고르기: ${JSON.stringify(CHOICE)}` }] },
    ]);
    const { id } = await t.give('로그인 화면 다시 만들어 줘', { want: 'me' });
    const jobs = async () => (await t.get('/threads/' + id)).items.filter(i => i.kind === 'job').length, before = await jobs();
    await t.press(`${HOME} ${card('write-there')}`);
    await t.write(HOME + ' .tc-write input', words);
    await t.keys('Enter');
    await t.heard(CHOICE.q);
    await ended(t, id, `${words} 두었어요`);
    await t.same(jobs, before, '답한 말로 일이 더 생겼어요');
    await nothingLeft(t);
  });
}

/// 일하던 AI 가 결과 끝에 적어 청한 것.
async function wanted(t) {
  await t.check('AI 가 결과 끝에 청한 예약: 만들지 묻고, 만들지 않기를 누르면 생기지 않으며, 만들기를 누르면 자동화에 생김', async () => {
    t.acts([{ when: '지표 정리', plan: { title: '지표 정리' }, do: [{ end: '정리했어요.\n\n요약: 지표를 정리했어요.\n파일: 없음\n예약: 매주 월요일 9시 | 지표 다시 보기' }] }]);
    let { id } = await t.give('지표 정리 해 줘', { want: 'me' });
    await t.sees(HOME + ' >> text=/지표 다시 보기/');
    const made = async () => (await t.get('/schedule')).schedule.some(s => s.text === '지표 다시 보기');
    if (await made()) throw Error('묻기 전에 예약이 생겼어요');
    await t.press(`${HOME} ${answer('만들지 않기')}`);
    await nothingLeft(t);
    if (await made()) throw Error('만들지 않기로 했는데 예약이 생겼어요');
    ({ id } = await t.give('지표 정리 또 해 줘', { want: 'me' }));
    await t.press(`${HOME} ${answer('예약 만들기')}`);
    await t.until(async () => (await t.get('/schedule')).schedule.some(s => s.text === '지표 다시 보기' && s.thread === id), '그 스레드의 예약이 생기지 않아요');
    await nothingLeft(t);
  });
  await t.check('AI 가 결과 끝에 청한 로그인: 어디로 가는지와 그 결과가 보이고 결과의 링크가 브라우저에 열림. 나중에를 누르면 열지 않고 걷힘', async () => {
    t.acts([{ when: '깃허브 올리기', plan: { title: '깃허브 올리기' }, do: [{ end: '요약: 로그인만 남았어요.\n파일: 없음\n로그인: https://github.com/login | GitHub' }] }]);
    await t.give('깃허브 올리기 해 줘', { want: 'me' });
    await t.sees(HOME + ' >> text=/github\\.com/');
    await t.sees(`${HOME} ${answer('로그인 열기')}`);
    await t.press(`${HOME} ${card('open')}`);
    await t.sees(/로그인만 남았어요/);
    await t.outside(() => t.press('[data-rc^="next:"]:has-text("링크 열기")'), /^https:\/\/github\.com\/login$/);
    await home(t);
    await t.press(`${HOME} ${answer('나중에')}`);
    await nothingLeft(t);
  });
}

/// 로그인만 남은 일에서 나아가는 쪽. 브라우저는 plop 이 이 PC 에서 연다.
async function signedIn(t) {
  if (WIN) await t.check('로그인 열기: 브라우저에 그 주소가 열리고, 마쳤는지 물어 이어 하기를 누르면 멈춘 데서 이어서 끝냄', async () => {
    t.acts([
      { when: '로그인을 마쳤어', do: [{ end: '요약: 저장소까지 올렸어요.\n파일: 없음' }] },
      { when: '저장소 올리기', plan: { title: '저장소 올리기' }, do: [{ end: '요약: 로그인만 남았어요.\n파일: 없음\n로그인: https://github.com/login | GitHub' }] },
    ]);
    const { id } = await t.give('저장소 올리기 해 줘', { want: 'me' });
    await home(t);
    await t.outside(() => t.press(`${HOME} ${answer('로그인 열기')}`), /^https:\/\/github\.com\/login/);
    await t.press(`${HOME} ${answer('이어 하기')}`);
    await ended(t, id, '저장소까지 올렸어요');
    await nothingLeft(t);
  });
}

async function stopped(t) {
  let id;
  await t.check('내 차례에서 빼기: 카드가 바로 사라지고, 되돌리기를 누르면 다시 나옴', async () => {
    t.acts([{ when: '창고 정리', plan: { title: '창고 정리' }, do: [{ fail: '창고 문이 잠겨 있어요' }] }]);
    ({ id } = await t.give('창고 정리 해 줘', { want: 'me' }));
    await t.press(`${HOME} ${card('close')}`);
    await t.gone(HOME + ':not(.tc-held)');
    await t.press('#toast[data-note=undo] button[aria-label="되돌리기"]');
    await t.sees(HOME);
  });
  await t.check('멈춘 일: 까닭이 보이고, 다시 하기를 누르면 이어서 끝냄', async () => {
    await t.sees(HOME + ' >> text=/창고 문이 잠겨 있어요/');
    t.acts([{ when: '.', do: [{ end: '요약: 이번에는 끝냈어요.\n파일: 없음' }] }]);
    await t.press(`${HOME} ${answer('다시')}`);
    await ended(t, id, '이번에는 끝냈어요');
    await nothingLeft(t);
  });
}

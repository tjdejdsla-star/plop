// Google: 앱 등록, 브라우저로 로그인하고 돌아오기, 계정 여럿, 메일 보내기와 Drive 에 올리기, 끊기. 그리고 Claude 계정에 연결해 둔 캘린더·메일·드라이브.
// 로그인 화면은 진짜 Google 의 주소가 열리는 것까지 보고, 동의하고 돌아온 뒤부터는 가짜 Google 이 받는다(google.mjs).
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Google } from '../google.mjs';
import { does } from '../hand.mjs';
import { open, row, s3 } from '../settings.mjs';
import { ended, HOME, need, work, YES, NO } from './asks.mjs';

export const title = 'Google 과 바깥 연결';
const PANEL = '#wdS .direct-panel', LOGIN = /accounts\.google\.com\/o\/oauth2/;
const el = id => `${PANEL} #direct-${id}`;
const account = name => `${PANEL} .s3r[data-uid]:has-text("${name}")`;
const act = (name, what) => `${account(name)} [data-g=${what}]`;
const DESKTOP = { installed: { client_id: '123456-abcdef.apps.googleusercontent.com', client_secret: 'GOCSPX-made-up' } };
/// 안내의 링크마다 열려야 하는 곳.
const CLOUD = [['Google Cloud', /projectcreate/], ['Gmail API', /gmail\.googleapis\.com/], ['Google Drive API', /drive\.googleapis\.com/], ['Google Auth Platform', /auth\/audience/], ['클라이언트', /auth\/clients/]];
const LETTER = { to: 'friend@example.com', subject: '회의 시간', body: '세 시에 봐요.' };

export async function run(t) {
  const far = new Google(t.plop.port + 9);
  await far.open();
  try {
    await t.start({ env: { PLOP_FAKE_GOOGLE: String(far.port) } });
    await clear(t);
    await register(t);
    await signIn(t, far);
    await several(t, far);
    await listed(t);
    await send(t, far);
    await leave(t, far);
    await links(t);
  } finally {
    await clear(t).catch(() => {});
    far.close();
  }
}

const state = t => t.get('/internal/direct/google');
/// 그 설정 화면이 보낸 것처럼.
const tell = (t, body) => fetch(t.plop.url + '/internal/direct', { method: 'POST', body: JSON.stringify(body), headers: { 'Content-Type': 'application/json', 'X-Plop-Settings': 'direct', Origin: t.plop.url } });
/// 계정과 등록은 자료 폴더가 아니라 자격 증명 관리자에 있어, 자료를 비워도 남는다.
async function clear(t) {
  for (const a of (await state(t)).accounts || []) await tell(t, { action: 'disconnect', uid: a.uid });
  if ((await state(t)).registered) await tell(t, { action: 'forget' });
}
const page = async t => { await open(t, 'eng'); await t.press('#wdS [data-account=add]'); await t.press('#wdS .acct-kind[data-id=google]'); await t.press('#wdS [data-account=next]'); };
/// 물어보는 창(confirm, prompt)에 답하며 누른다. 그 창에 적힌 글을 준다.
const answering = async (t, where, reply) => {
  const [d] = await Promise.all([t.page.waitForEvent('dialog'), t.press(where), t.page.waitForEvent('dialog').then(d => (reply === false ? d.dismiss() : d.accept(reply)))]);
  return d.message();
};

async function register(t) {
  await t.check('계정 더하기에서 Google: 등록이 먼저라고 알리고, 누르면 등록하는 화면이 열림', async () => {
    await page(t);
    await t.sees(/처음 한 번 Google Cloud 앱을 등록해야 해요/);
    await t.press('#wdS [data-account=register]');
    await t.sees(el('desktop'));
    await t.same(() => t.text('#wdS .s3bk'), 'AI', '돌아갈 곳의 이름이 달라요');
  });
  await t.check('처음 연결할 때 필요한 파일: 안내의 다섯 곳이 저마다 맞는 Google Cloud 화면을 브라우저에 엶', async () => {
    await t.press(`${el('help')} summary`);
    for (const [name, at] of CLOUD) await t.outside(() => t.press(`${el('help')} a:text-is("${name}")`), at);
    await t.press(`${el('help')} summary`);
  }, { seconds: 120 });
  await t.check('등록하기: 엉뚱한 파일은 까닭을 말하고, 맞는 JSON 은 받아 계정 추가가 켜짐', async () => {
    const file = join(t.plop.box, 'desktop.json'), choose = async text => { writeFileSync(file, text); await t.page.locator(el('desktop')).setInputFiles(file); await t.press(el('register')); };
    await t.press(`${el('help')} summary`);
    await t.sees(`${el('help')} a[href*="console.cloud.google.com/auth/clients"]`);
    await choose('{"web": {}}');
    await t.sees(/데스크톱 앱 유형의 OAuth JSON/);
    await choose('글');
    await t.sees(/JSON 파일을 읽을 수 없어요/);
    await choose(JSON.stringify(DESKTOP));
    await t.sees(/이 PC에 등록했어요/);
    await t.gone(el('setup'));
    if (await t.find(el('open')).isDisabled()) throw Error('등록했는데 계정 추가가 눌리지 않아요');
  }, { fine: /POST \/internal\/direct$/ });
}

/// 계정 추가를 눌러 브라우저에 열린 로그인 주소를 받는다.
async function login(t, label, off = []) {
  await t.press(el('open'));
  await t.write(el('label'), label);
  for (const k of off) await t.press(el(k));
  return t.outside(() => t.press(el('connect')), LOGIN);
}

async function signIn(t, far) {
  await t.check('계정 추가의 칸: 쓸 기능을 모두 끄면 계속할 수 없고, 다시 켜면 되고, 취소하면 닫힘', async () => {
    await t.press(el('open'));
    for (const k of ['mail', 'drive']) await t.press(el(k));
    if (!await t.find(el('connect')).isDisabled()) throw Error('고른 기능이 없는데 계속할 수 있어요');
    await t.press(el('mail'));
    if (await t.find(el('connect')).isDisabled()) throw Error('메일을 켰는데 계속할 수 없어요');
    await t.press(el('drive'));
    await t.press(el('close'));
    await t.gone(el('form'));
  });
  await t.check('계정 추가: 브라우저에 Google 로그인이 열리고, 고른 기능만 부탁함. 동의하고 돌아오면 목록에 저절로 나타남', async () => {
    const at = await login(t, '학교'), scope = new URL(at).searchParams.get('scope');
    if (!/gmail\.send/.test(scope) || !/drive\.file/.test(scope) || /readonly|mail\.google\.com/.test(scope)) throw Error(`부탁한 것이 달라요: ${scope}`);
    await t.sees(/브라우저에서 Google 로그인을 마쳐 주세요/);
    const said = await far.back(at, 'school');
    if (!said.includes('Google 계정을 연결했어요')) throw Error(`브라우저에 보인 말이 달라요: ${said.slice(-200)}`);
    await t.sees(account('school@example.com'), 12);
    await t.sees(account('Gmail 보내기, Drive 올리기'));
  });
  await t.check('같은 주소로 또 돌아와도 받지 않고, 동의하지 않으면 취소로 끝남. 다시 시도하면 새 로그인이 열림', async () => {
    const at = await login(t, '');
    await far.back(at, '');
    await t.sees(/Google 연결을 취소했어요/, 12);
    const late = await far.back(at, 'thief').catch(() => '닫힘');
    if (late.includes('연결했어요')) throw Error('끝난 요청이 받아졌어요');
    const again = await t.outside(() => t.press(`${PANEL} [data-gw=go]:text-is("다시 시도")`), LOGIN);
    if (again === at) throw Error('끝난 주소가 다시 열렸어요');
    await far.back(again, '');
    await t.press(`${PANEL} [data-gw=cancel]:text-is("닫기")`, { timeout: 12000 });
    await t.gone(el('form'));
    await t.same(async () => (await state(t)).accounts.length, 1, '계정의 수가 달라요');
  }, { seconds: 120 });
  await t.check('기다리는 중에: 막혔을 때의 안내가 펼쳐지고, 다시 열기는 같은 주소를 열고, 연결 취소를 누르면 아무것도 남지 않음', async () => {
    const at = await login(t, '');
    await t.press(`${PANEL} [data-gw=help]`);
    await t.outside(() => t.press(`${PANEL} a:text-is("대상 화면 열기")`), /auth\/audience/);
    const again = await t.outside(() => t.press(`${PANEL} [data-gw=go]:text-is("다시 열기")`), LOGIN);
    if (new URL(again).searchParams.get('state') !== new URL(at).searchParams.get('state')) throw Error('다시 열었는데 다른 요청이에요');
    await t.press(`${PANEL} [data-gw=cancel]`);
    await t.gone(el('form'));
    await t.same(async () => (await state(t)).pending, false, '아직 기다리고 있어요');
  }, { seconds: 120 });
}

async function several(t, far) {
  await t.check('둘째 계정: 메일만 고르면 메일만 부탁하고, 기본으로·별칭이 먹음', async () => {
    const at = await login(t, '집', ['drive']);
    if (/drive/.test(new URL(at).searchParams.get('scope'))) throw Error('고르지 않은 Drive 를 부탁했어요');
    await far.back(at, 'home', ['mail']);
    await t.sees(account('home@example.com'), 12);
    await t.press(act('home@example.com', 'default'));
    await t.sees(`${account('home@example.com')} >> text=기본`);
    await answering(t, act('home@example.com', 'rename'), '우리 집');
    await t.sees(account('우리 집'));
    await t.press(act('school@example.com', 'default'));
    await t.sees(`${account('school@example.com')} >> text=기본`);
  });
  await t.check('설정 › AI 의 계정 목록에도 두 계정이 보이고, 다시 읽어도 그대로', async () => {
    await t.press('#wdS .s3bk');
    await t.reload();
    await open(t, 'eng');
    for (const name of ['학교', '우리 집']) await t.sees(`#wdS .account-row:has-text("${name}")`, 12);
    await t.page.keyboard.press('Escape');
    await t.gone('.settings-layer');
  });
}

/// 설정 › AI 의 계정 목록에서 바로 하는 것들.
async function listed(t) {
  const line = name => `#wdS .account-row:has-text("${name}")`, act = (name, what) => `${line(name)} [data-account=${what}]`, SHEET = '#wdS .acct-sheet';
  await t.check('설정 › AI 의 계정 목록에서: 기본으로 바꾸고, 별칭을 고치고, 해제를 취소하면 그대로', async () => {
    const main = async () => (await state(t)).accounts.find(a => a.default).email;
    await open(t, 'eng');
    await t.press(act('우리 집', 'gdefault'), { timeout: 12000 });
    await t.same(main, 'home@example.com', '기본 계정이 바뀌지 않았어요');
    await t.press(act('학교', 'gdefault'));
    await t.same(main, 'school@example.com', '기본 계정이 되돌아오지 않았어요');
    await answering(t, act('우리 집', 'grename'), '집 계정');
    await t.sees(line('집 계정'), 12);
    const asked = await answering(t, act('집 계정', 'gremove'), false);
    if (!asked.includes('home@example.com')) throw Error(`무엇을 해제하는지 묻지 않아요: ${asked}`);
    await t.same(async () => (await state(t)).accounts.length, 2, '취소했는데 해제됐어요');
  });
  await t.check('설정 › AI 의 계정 더하기에서 Google: 쓸 기능을 고르고 계속하면 고른 것만 부탁하는 로그인이 열림', async () => {
    await t.press('#wdS [data-account=add]');
    await t.press(`${SHEET} .acct-kind[data-id=google]`);
    await t.press('#wdS [data-account=next]');
    for (const k of ['mail', 'drive']) await t.press(`${SHEET} [data-account=svc][data-id=${k}]`);
    if (!await t.find(`${SHEET} [type=submit]`).isDisabled()) throw Error('고른 기능이 없는데 계속할 수 있어요');
    await t.press(`${SHEET} [data-account=svc][data-id=mail]`);
    const scope = new URL(await t.outside(() => t.press(`${SHEET} [type=submit]`), LOGIN)).searchParams.get('scope');
    if (!/gmail\.send/.test(scope) || /drive/.test(scope)) throw Error(`부탁한 것이 달라요: ${scope}`);
    await t.press(`${SHEET} [data-gw=help]`);
    await t.outside(() => t.press(`${SHEET} a:text-is("대상 화면 열기")`), /auth\/audience/);
    await t.outside(() => t.press(`${SHEET} [data-gw=go]:text-is("다시 열기")`), LOGIN);
    await t.press(`${SHEET} [data-gw=cancel]`);
    await t.gone(SHEET);
    await t.keys('Escape');
    await t.gone('.settings-layer');
  }, { seconds: 120 });
}

async function send(t, far) {
  const letter = work('회의 시간', { call: 'plop_gmail_send', with: LETTER });
  await t.check('메일 보내기: 받는 사람과 글이 카드에 보이고, 허용하면 기본 계정으로 한 번만 감', async () => {
    t.acts([letter]);
    const { id } = await t.give('friend@example.com 에게 회의 시간을 메일로 보내 줘', { want: 'me' });
    await t.press('#rail ' + does('home'));
    await t.press(HOME + ' ' + does('decision-details'));
    for (const word of ['school@example.com', LETTER.to, LETTER.body]) await t.sees(`.mine >> text=${word}`);
    await t.press(need('이번만 허용'));
    await ended(t, id, YES);
    const [m] = far.mails;
    if (far.mails.length !== 1 || m.who !== 'school' || !m.text.includes(`To: ${LETTER.to}`) || !m.text.includes(Buffer.from(LETTER.body).toString('base64'))) throw Error(`간 메일이 달라요: ${JSON.stringify(far.mails)}`);
    await t.press(does('aux-close'));
  });
  await t.check('메일 보내기를 거절하면 가지 않음', async () => {
    const { id } = await t.give('friend@example.com 에게 회의 시간을 메일로 다시 보내 줘', { want: 'me' });
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('거절'));
    await ended(t, id, NO);
    if (far.mails.length !== 1) throw Error('거절했는데 갔어요');
    await t.press(does('aux-close'));
  });
  await t.check('Drive 에 올리기: 만든 파일이 새 파일로 올라가고, 내용이 그대로인지 확인함', async () => {
    t.acts([work('안내문', { write: '안내문.txt', text: '소풍은 금요일이에요.' }, { call: 'plop_drive_upload', with: { file: '{file}' } })]);
    const { id } = await t.give('안내문을 만들어 내 구글 드라이브에 올려 줘', { want: 'me' });
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('이번만 허용'));
    await ended(t, id, YES);
    const [f] = far.files;
    if (far.files.length !== 1 || f.text !== '소풍은 금요일이에요.' || !f.name.includes('안내문')) throw Error(`올라간 것이 달라요: ${JSON.stringify(far.files)}`);
    await t.press(does('aux-close'));
  });
}

async function leave(t, far) {
  await t.check('다시 확인: 다른 곳에서 바뀐 것이 바로 보임', async () => {
    await open(t, 'mac', true);
    await t.press(s3('directopen'));
    const { uid } = (await state(t)).accounts.find(a => a.email === 'home@example.com');
    await t.sees(account('집 계정'));
    await tell(t, { action: 'rename', uid, label: '밖에서 바꾼 이름' });
    await t.press(el('refresh'));
    await t.sees(account('밖에서 바꾼 이름'));
  });
  await t.check('해제: 물어본 뒤 Google 에서도 거두고 목록에서 빠짐. 취소하면 그대로', async () => {
    await answering(t, act('home@example.com', 'disconnect'), false);
    await t.sees(account('home@example.com'));
    const asked = await answering(t, act('home@example.com', 'disconnect'));
    if (!asked.includes('이 PC')) throw Error(`물음의 글이 달라요: ${asked}`);
    await t.gone(account('home@example.com'));
    if (!far.gone.includes('home')) throw Error('Google 에는 허락이 남았어요');
  });
  await t.check('남은 계정까지 해제하고 등록 지우기: 처음으로 돌아감', async () => {
    await answering(t, act('school@example.com', 'disconnect'));
    await t.sees(/연결된 계정이 없어요/);
    await t.press(`${el('saved')} summary`);
    await answering(t, el('forget'));
    await t.sees(el('setup'));
    await t.press('#wdS .s3bk');
  });
  await t.check('계정이 하나도 없을 때 설정 › AI 의 Google 연결: 계정 더하기가 Google 을 고른 채 열림', async () => {
    await open(t, 'eng');
    await t.press(s3('google'), { timeout: 12000 });
    await t.sees('#wdS .acct-kind[data-id=google][aria-pressed=true]');
    await t.keys('Escape');
    await t.gone('#wdS .acct-sheet');
  });
}

async function links(t) {
  const use = kind => s3('linkuse', { v: kind }), KINDS = ['calendar', 'mail', 'drive'], NAMES = ['Google 캘린더', 'Gmail', 'Google 드라이브'];
  await t.check('바깥 연결: 연결하지 않은 셋에 연결 단추가 있고, 누르면 Claude 의 연결 화면이 브라우저에 열림', async () => {
    t.acts([{ mcp: [] }]);
    await t.reload();
    await open(t, 'eng');
    await t.press(s3('linklook'));
    for (const name of NAMES) await t.sees(`${row(name)} button:text-is("연결")`, 15);
    for (const v of KINDS) await t.outside(() => t.press(s3('linkgo', { v })), /claude\.ai\/settings\/connectors/);
  }, { seconds: 90 });
  await t.check('Claude 에서 연결하고 이 창으로 돌아오면 저절로 켜지고, 할 수 있는 것이 보임', async () => {
    t.acts([{ mcp: ['claude.ai Google Calendar', 'claude.ai Gmail', 'claude.ai Google Drive'] }]);
    await t.page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await t.sees(use('calendar') + '[aria-checked=true]', 15);
    await t.sees(`${row('Google 캘린더')} >> text=일정 보기`);
    for (const kind of ['mail', 'drive']) await t.sees(use(kind) + '[aria-checked=true]');
  });
  await t.check('캘린더를 묻는 말: 보기 도구만 열려 바로 답하고, 끄면 꺼 두었다고 알림', async () => {
    const talk = [{ mcp: ['claude.ai Google Calendar', 'claude.ai Gmail', 'claude.ai Google Drive'] }, { when: '캘린더', talk: '내일은 세 시에 회의가 있어요.' }];
    t.acts(talk);
    await t.post('/capture', { text: '내일 캘린더 일정 뭐 있어?', from: 'windows' });
    await t.until(() => t.told('chat').some(l => l.text.includes('캘린더') && l.args.join(' ').includes('Google_Calendar__list_events') && !l.args.join(' ').includes('Google_Calendar__delete_event')), '캘린더의 보기 도구가 열리지 않아요', 20);
    await t.press(use('calendar'));
    await t.sees(use('calendar') + '[aria-checked=false]');
    await t.same(async () => (await t.get('/connectors')).items.find(i => i.kind === 'calendar').state, 'paused', '끈 것이 몸통에 닿지 않았어요');
    await t.reload();
    await open(t, 'eng');
    await t.sees(use('calendar') + '[aria-checked=false]', 12);
    await t.press(use('calendar'));
    await t.sees(use('calendar') + '[aria-checked=true]');
  });
  await t.check('Gmail 과 Google 드라이브도 저마다 끄고 켤 수 있음', async () => {
    const now = async kind => (await t.get('/connectors')).items.find(i => i.kind === kind).state;
    for (const kind of ['mail', 'drive']) for (const [lit, want] of [['false', 'paused'], ['true', 'on']]) {
      await t.press(use(kind));
      await t.sees(`${use(kind)}[aria-checked=${lit}]`);
      await t.same(() => now(kind), want, `${kind} 의 스위치가 몸통에 닿지 않았어요`);
    }
  });
}

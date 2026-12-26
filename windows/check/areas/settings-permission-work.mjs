// 설정 › 권한에서 정한 것이 다음 일에 정말 먹는지, 그 일들이 권한 기록과 허용한 항목에 어떻게 남는지.
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { WIN } from '../hand.mjs';
import { open, PANE, permit as set } from '../settings.mjs';

export const title = '설정 › 권한이 먹는지';
const INSTALL = 'winget install --id Plop.Sample', RUN = 'python make.py';
const RISKY = 'DENY\n출처를 알 수 없어요';

export async function run(t) {
  await t.start();
  await works(t);
  await log(t);
}

// ---------------------------------------------------------------- 정한 것이 다음 일에 먹는지
/// 그 명령을 쓰는 일을 맡겼을 때 무엇이 되는지: 'ask' 물음, 'do' 묻지 않고 함, 'no' 묻지 않고 하지 않음, 'last' 다 한 뒤에 물음(답하지 않고 둔다).
/// 마지막 물음은 일이 끝난 조금 뒤에 붙으므로 last 면 그것이 뜰 때까지 기다린다.
/// 물었으면 answer 로 답한다(함수면 화면에서 누른다). review 는 Auto 의 검토 AI 가 할 말.
async function meets(t, command, { answer = { allow: false }, review = 'ASK\n모르겠어요', last = false } = {}) {
  const word = `${++meets.n}번 도구 점검`;
  t.acts([
    { when: '권한 검토자', words: review },
    { when: word, plan: { title: word }, do: [{ ask: command }, { end: '요약: 했어요.\n파일: 없음', refused: '요약: 하지 못했어요.\n파일: 없음' }] },
  ]);
  const had = new Set((await t.threads()).map(l => l.id));
  await t.post('/capture', { text: `${word} 해 줘`, from: 'windows' });
  const line = await t.until(async () => (await t.threads()).find(l => !had.has(l.id) && (last ? l.need?.form === 'last' : ['me', 'new'].includes(l.phase))), last ? '다 한 뒤에 묻지 않아요' : '일이 끝나지도 묻지도 않아요', 40);
  if (line.need?.form === 'last') return 'last';
  if (line.phase === 'me') {
    await (typeof answer === 'function' ? answer() : t.post(line.need.acts[0].call.path, answer));
    await t.phase(line.id, 'new');
    return 'ask';
  }
  return line.sub.startsWith('했어요') ? 'do' : 'no';
}
meets.n = 0;

async function meetsAre(t, want, how) {
  for (const [command, result] of want) {
    const got = await meets(t, command, { ...how, last: result === 'last' });
    if (got !== result) throw Error(`${command}: ${SAY[got]} (바라는 것: ${SAY[result]})`);
  }
}
const SAY = { ask: '물었어요', do: '묻지 않고 했어요', no: '묻지 않고 하지 않았어요', last: '다 한 뒤에 물었어요' };

/// 지우면 안 되는 원본 하나와, 그것을 지우는 명령. 어느 폴더에서 하는지 적힌 명령만 plop 이 적어 두었다 묻는다.
function precious(t) {
  const home = WIN ? process.env.USERPROFILE : join(t.plop.box, 'home'), keep = join(home, 'plop-check-keep');
  mkdirSync(keep, { recursive: true });
  writeFileSync(join(keep, '원본.txt'), '하나뿐인 글');
  return { keep, command: `cd "${home}" && rm -rf plop-check-keep` };
}

/// 다 한 뒤의 물음에서 그 단추를 누른다. words 가 있으면 적어 보낸다. 그 스레드가 fine 한 꼴이 될 때까지 기다린다.
async function final(t, name, fine, why, words) {
  const { id } = (await t.threads()).find(l => l.need?.form === 'last'), CARD = '#side-body .tc';
  await t.press(`${CARD} [data-tc^="act:"]:has-text("${name}")`);
  if (words) {
    await t.write(CARD + ' .tc-write input', words);
    await t.press(CARD + ' [data-tc=write]');
  }
  await t.until(async () => (await t.threads()).find(l => l.id === id && fine(l)), why, 40);
}

async function works(t) {
  await t.check('Basic 으로 맡긴 일: 설치도 처음 쓰는 명령도 물어봄', async () => {
    await set(t, { level: 'basic', preset: 'normal', forget: true });
    await meetsAre(t, [[INSTALL, 'ask'], [RUN, 'ask']]);
  });
  await t.check('Basic 에서 한 번 허용한 명령은 다음부터 묻지 않고, 설치는 또 물어봄', async () => {
    await set(t, { level: 'basic', preset: 'normal', forget: true });
    await meets(t, RUN, { answer: { allow: true } });
    await meets(t, INSTALL, { answer: { allow: true } });
    await meetsAre(t, [[RUN, 'do'], [INSTALL, 'ask']]);
  });
  await t.check('Manual 로 맡긴 일: 종류마다 정한 대로 묻고, 하고, 막음', async () => {
    await set(t, { level: 'manual', forget: true });
    for (const [mode, result] of [['allow', 'do'], ['ask', 'ask'], ['block', 'no']]) {
      await t.post('/permissions', { modes: { command: mode } });
      await meetsAre(t, [[RUN, result]]);
    }
  });
  await t.check('Auto 로 맡긴 일: 명령은 그냥 하고, 설치는 검토 AI 가 괜찮다면 하고, 위험하다면 막고, 모르겠다면 물어봄', async () => {
    await set(t, { level: 'auto', preset: 'normal', forget: true });
    await meetsAre(t, [[RUN, 'do'], [INSTALL, 'do']], { review: 'ALLOW\n맡긴 일에 필요해요' });
    await meetsAre(t, [[INSTALL, 'no']], { review: RISKY });
    await meetsAre(t, [[INSTALL, 'ask']]);
  });
  await t.check('Manual 에서 금지로 둔 것은 Auto 로 바꿔도 하지 않음', async () => {
    await set(t, { level: 'manual', modes: { command: 'block' } });
    await t.post('/permissions', { level: 'auto' });
    await meetsAre(t, [[RUN, 'no']]);
  });
  await t.check('Super 로 맡긴 일: 명령과 설치를 묻지 않고 함', async () => {
    await set(t, { level: 'super', preset: 'normal', forget: true });
    await meetsAre(t, [[RUN, 'do'], [INSTALL, 'do']]);
  });
  await t.check('Super 여도 원본을 지우는 일은 하지 않고 적어 두었다가 다 한 뒤 한 장으로 물어보고, 허락하면 그때 함', async () => {
    await set(t, { level: 'super', forget: true });
    const { keep, command } = precious(t);
    try {
      await meetsAre(t, [[command, 'last']]);
      if (!existsSync(keep)) throw Error('묻기 전에 지웠어요');
      t.acts([{ when: '마지막 확인', do: [{ ask: command }, { end: '요약: 지웠어요.\n파일: 없음', refused: '요약: 막혔어요.\n파일: 없음' }] }]);
      await final(t, '지우기', l => l.phase === 'new' && l.sub.startsWith('지웠어요'), '허락해도 하지 않아요');
    } finally {
      rmSync(keep, { recursive: true });
    }
    await meetsAre(t, [[command, 'do']]);
  });
  await t.check('Super 의 마지막 확인에 하지 않기를 누르면 원본이 남고, 고칠 곳을 적어 보내면 그 말이 AI 에게 가고 원본이 남음', async () => {
    await set(t, { level: 'super', forget: true });
    const { keep, command } = precious(t), left = () => { if (!existsSync(keep)) throw Error('하지 말라는데 지웠어요'); };
    try {
      await meetsAre(t, [[command, 'last']]);
      await final(t, '하지 않기', l => l.phase === 'done', '하지 않기를 눌러도 정리되지 않아요');
      left();
      await meetsAre(t, [[command, 'last']]);
      t.acts([{ when: '그건 두고 이름만 바꿔 줘', do: [{ end: '요약: 이름만 바꿨어요.\n파일: 없음' }] }]);
      await final(t, '고칠 곳 말하기', l => l.phase === 'new' && l.sub.startsWith('이름만 바꿨어요'), '고칠 곳이 AI 에게 가지 않았어요', '그건 두고 이름만 바꿔 줘');
      left();
    } finally {
      rmSync(keep, { recursive: true });
    }
  });
  await t.check('AI 마다 정한 권한이 먹음: 전체는 Basic, Claude 만 Super 면 설치를 묻지 않음', async () => {
    await set(t, { level: 'basic', forget: true, engine_level: { engine: 'claude', level: 'super' } });
    await meetsAre(t, [[INSTALL, 'do']]);
    await t.post('/permissions', { engine_level: { engine: 'claude', level: 'base' } });
    await meetsAre(t, [[INSTALL, 'ask']]);
  });
}

// ---------------------------------------------------------------- 권한 기록과 허용한 항목
async function log(t) {
  const FILTER = '#pmBox [aria-label="권한 기록 거르기"] button', LINE = '#pmBox .s3x .s3r';
  const openLog = async () => {
    await t.reload();
    await open(t, 'perm');
    await t.press('#pmBox button:has-text("권한 기록")');
    await t.sees('#pmBox h1:text-is("권한 기록")');
  };
  await t.check('권한 기록: 묻지 않고 한 것은 자동, 내가 답한 것은 허용이나 거절, 고칠 곳을 적은 것은 물음으로 나옴', async () => {
    await openLog();
    const words = (await t.get('/permissions/log?days=7')).rows.map(r => ({ auto: '자동', denied: r.pass ? '이번만 해도 돼요' : '거절', super: 'Super' })[r.kind] || (r.status === 'allowed' ? '허용' : '물음'));
    await t.same(() => t.page.locator(`${LINE} .s3lv > :first-child`).allInnerTexts().then(l => l.map(s => s.trim()).join()), words.join(), '줄의 이름이 한 일과 달라요');
  });
  await t.check('권한 기록 거르기: 자동, 물음, 거절, Super, 모두를 누르면 그것만 남음', async () => {
    await openLog();
    const { counts, rows } = await t.get('/permissions/log?days=7');
    for (const [name, want] of [['자동', counts.auto], ['물음', counts.asked], ['거절', counts.denied], ['Super', counts.super], ['모두', rows.length]]) {
      await t.press(`${FILTER}:text-is("${name}")`);
      await t.same(() => t.count(LINE), want, `${name} 의 줄 수가 달라요`);
    }
  });
  await t.check('권한 기록의 줄: 누르면 그 일로 가고, 다시 열면 권한 단추로 돌아옴', async () => {
    await openLog();
    await t.press(`${LINE}[role=button]`);
    await t.gone(PANE);
    await openLog();
    await t.press('#pmBox .s3bk');
    await t.sees('#pmBox h1:text-is("권한")');
  });
  await t.check('권한 기록의 이번만 해도 돼요: 누르면 막혔던 일이 다음 한 번만 지나감', async () => {
    await set(t, { level: 'auto', preset: 'normal', forget: true });
    await meetsAre(t, [[INSTALL, 'no']], { review: RISKY });
    await openLog();
    await t.press('#pmBox .s3pass');
    await t.sees('#pmBox small:has-text("이번만 허용함")');
    await meetsAre(t, [[INSTALL, 'do'], [INSTALL, 'no']], { review: RISKY });
  });
  await t.check('허용한 항목: 하나를 지우면 그것만 사라지고 다음 일은 다시 물어봄', async () => {
    await allowed(t);
    await t.press(`${FORGET}[aria-label="python 실행 지우기"]`);
    await t.same(() => t.count(FORGET), 1, '지운 줄이 남아 있어요');
    await t.until(async () => (await t.get('/remembered')).items.length === 1, '몸통에서 지워지지 않아요');
    await meetsAre(t, [[RUN, 'ask'], ['node build.js', 'do']]);
  });
  await t.check('허용한 항목 모두 지우기: 되묻고, 취소하면 그대로, 누르면 모두 지워지고 권한 장의 줄도 사라짐', async () => {
    await allowed(t);
    await t.button('모두 지우기');
    await t.button('취소');
    await t.same(() => t.count(FORGET), 2, '취소했는데 줄이 줄었어요');
    await t.button('모두 지우기');
    await t.press('#pmBox .s3b.dk:text-is("모두 지우기")');
    await t.sees('#pmBox >> text=허용한 항목이 없어요');
    await t.until(async () => !(await t.get('/remembered')).items.length, '몸통에서 지워지지 않아요');
    await t.press('#pmBox .s3bk');
    await t.sees('#pmBox h1:text-is("권한")');
    await t.gone('#pmBox button:has-text("허용한 항목")');
    await meetsAre(t, [[RUN, 'ask']]);
  });
}

const FORGET = '#pmBox [aria-label$=" 지우기"]';
/// 명령 둘을 허용해 둔 채로 허용한 항목 장을 연다.
async function allowed(t) {
  await set(t, { level: 'basic', preset: 'normal', forget: true });
  for (const command of [RUN, 'node build.js']) await meets(t, command, { answer: { allow: true } });
  await t.reload();
  await open(t, 'perm');
  await t.press('#pmBox button:has-text("허용한 항목")');
  await t.sees('#pmBox h1:text-is("허용한 항목")');
  await t.same(() => t.count(FORGET), 2, '허용한 것이 다 나오지 않아요');
}

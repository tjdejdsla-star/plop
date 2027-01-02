// 터미널: 열고 치고 붙이고 멈추고 닫기, 여럿 오가기, 크기, 이 폴더의 명령, 열린 포트.
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { does, WIN } from '../hand.mjs';
import { nap } from '../plop.mjs';
import { chosen, ground, open, place, view } from '../panel.mjs';

export const title = '터미널';
const SHELL = '.terminal pre.shell', TABS = '.term-tabs ', FOOT = '#inspect-footer ', STATUS = '#term-status';
/// 명령 하나가 낸 긴 글. 한 줄로 줄여 보이다가 누르면 처음부터 끝까지 나온다
const LONG = Array.from({ length: 600 }, (_, i) => `줄 ${i + 1}`).join('\n');
/// 칸보다 긴데 낸 글은 없는 명령
const WIDE = 'node -e "' + '1;'.repeat(150) + '"';
const WORK = '.terminal .cmds', RAW = TABS + 'button >> text=나온 그대로';
const SERVER = `require('http').createServer((q, r) => r.end('OPEN')).listen(+process.argv[2], '127.0.0.1', function () { console.log('켜짐 http://localhost:' + this.address().port); });`;
const SLEEP = WIN ? 'ping -t 127.0.0.1' : 'sleep 300';
/// 껍데기가 셈한 답이 나와야 정말 돈 것이다. 친 글이 그대로 보이는 것과 갈린다.
const plus = (a, b) => (WIN ? `$(${a}+${b})` : `$((${a}+${b}))`);
const echo = words => (WIN ? `echo "${words}"` : `echo ${words}`);

/// 셈을 시켜 봐야 친 글이 아니라 명령의 답인 줄 안다. 글은 창이 좁으면 두 줄로 갈라지기도 한다
const SUM = { pwsh: 'echo "kind-$(40+4)"', powershell: 'echo "kind-$(40+4)"', cmd: 'set /a 40+4' };

const says = (t, words, seconds = 15) => {
  let now = '', kept = '';   // kept: 몸통이 적어 둔 글. 껍데기가 답하지 않은 것과 화면에 닿지 않은 것을 가른다
  return t.until(async () => {
    if ((now = await t.text(SHELL)).includes(words)) return true;
    const last = (await t.get('/term')).terms.filter(v => v.alive).sort((a, b) => a.started - b.started).at(-1);
    kept = last ? (await t.get(`/term/${last.id}?since=-300`)).data : '';
  }, () => `터미널에 나오지 않아요: ${words}\n지금 보이는 끝: ${JSON.stringify(now.slice(-400))}\n적힌 끝: ${JSON.stringify(kept)}`, seconds);
};
const type = async (t, line) => { await t.press(SHELL); await t.page.keyboard.type(line); await t.keys('Enter'); };
const up = port => fetch(`http://127.0.0.1:${port}/`).then(r => r.ok, () => false);
const tabs = async t => (await t.page.locator(TABS + 'button').allInnerTexts()).map(s => s.trim());
const fresh = async t => { const n = (await tabs(t)).length; await t.press(FOOT + does('term-new')); await t.until(async () => (await tabs(t)).length === n + 1, '새 터미널이 생기지 않아요'); await t.sees(SHELL); };

export async function run(t) {
  await t.start({ config: { ram_gate: false } });
  // 점검용 서버 넷의 포트. plop 의 바로 옆 번호를 쓴다
  const [DEV, AI, OTHER, LAST] = [1, 2, 3, 4].map(n => t.plop.port + n);
  const folder = place(ground(t, '가게 서버'), { 'server.js': SERVER, 'package.json': JSON.stringify({ name: 'shop', scripts: { dev: `node server.js ${DEV}` } }) });
  t.acts([
    { when: '서버 폴더 살펴보기', plan: { title: '서버 폴더 살펴보기' }, do: [{ say: '폴더를 살펴볼게요.' }, { use: 'Bash', with: { command: 'node --version' }, out: LONG }, { use: 'Bash', with: { command: WIDE }, out: '' }, { end: '요약: 살펴봤어요.\n파일: 없음' }] },
    { when: '미리 보기 서버 켜기', plan: { title: '미리 보기 서버 켜기' }, do: [{ run: ['node', join(folder, 'server.js'), String(AI)] }, { say: '서버를 켰어요.' }, { wait: 40 }, { end: '요약: 켰어요.\n파일: 없음' }] },
  ]);
  await view(t, 'expert');
  const line = await t.give('서버 폴더 살펴보기', { folder: await chosen(t, folder) });
  await first(t, line);
  await typing(t);
  await stopping(t);
  await many(t, line);
  await size(t);
  await kinds(t);
  await ports(t, line, DEV);
  await others(t, line, AI, OTHER);
  await ending(t, LAST);
}

async function first(t, line) {
  await t.check('작업 출력: 돌린 명령과 결과 한 줄이 보이고, 누르면 낸 글이 처음부터 끝까지 펼쳐지고 접힘', async () => {
    await open(t, line, 'terminal');
    await t.same(async () => (await tabs(t)).join(), '작업 출력,나온 그대로', '탭이 달라요');
    await t.sees(WORK + ' code >> text=node --version');
    await t.until(async () => /^줄 \d+$/.test(await t.text(WORK + ' p')), '결과가 한 줄로 보이지 않아요');
    await t.press(WORK + ' button');
    await t.until(async () => { const all = await t.text(WORK + ' pre'); return all.startsWith('줄 1\n') && all.endsWith('줄 600'); }, '낸 글이 다 나오지 않아요');
    await t.press(WORK + ' button');
    await t.gone(WORK + ' pre');
  });
  await t.check('작업 출력: 잘린 긴 명령은 낸 글이 없어도 누르면 다 보이고, 다시 누르면 접힘', async () => {
    const code = t.page.locator(WORK + ' code').nth(1), tall = () => code.evaluate(n => n.clientHeight);
    const short = await tall();
    await t.press(t.page.locator(WORK + ' button').nth(1));
    await t.until(async () => await tall() > short * 2 && code.evaluate(n => n.scrollWidth <= n.clientWidth), '긴 명령이 다 보이지 않아요');
    await t.press(t.page.locator(WORK + ' button').nth(1));
    await t.same(tall, short, '접히지 않아요');
  });
  await t.check('나온 그대로: 작업이 낸 글이 그대로 보이고 끝난 일이라고 알림. 작업 출력으로 돌아옴', async () => {
    await t.press(RAW);
    await t.sees('.terminal pre >> text=폴더를 살펴볼게요');
    await t.same(() => t.text(STATUS), '종료됨 · 0', '끝난 일이라고 알리지 않아요');
    await t.press(TABS + 'button >> text=작업 출력');
    await t.sees(WORK + ' code >> text=node --version');
  });
  t.leave('작업 출력의 글이 있는 칸', '누르는 단추가 아니라 글쇠로 훑어 내리게 초점이 가는 칸이에요', /^output › 작업 출력$/);
  await t.check('새 터미널: 맡긴 폴더에서 열리고, 친 명령의 답이 나옴', async () => {
    await fresh(t);
    await type(t, echo('자리=' + (WIN ? '$(Split-Path -Leaf $PWD)' : '$(basename "$PWD")')));
    await says(t, '자리=가게 서버', 25);
  });
}

async function typing(t) {
  await t.check('명령 칸: 적고 보내기를 누르거나 Enter 를 치면 돌고, 칸이 비워짐', async () => {
    await t.write('#command', echo('단추-' + plus(1, 2)));
    await t.press('.terminal ' + does('term-write'));
    await says(t, '단추-3');
    await t.same(() => t.page.inputValue('#command'), '', '칸이 비워지지 않아요');
    await t.write('#command', echo('자판-' + plus(2, 2)));
    await t.keys('Enter');
    await says(t, '자판-4');
  });
  await t.check('붙여넣기: Ctrl+V 로 한글까지 그대로 들어감', async () => {
    await t.page.evaluate(s => navigator.clipboard.writeText(s), echo('붙인 글-' + plus(2, 3)));
    await t.press(SHELL);
    await t.keys('Control+v', 'Enter');
    await says(t, '붙인 글-5');
  });
  await t.check('글을 고르고 Ctrl+C: 고른 글이 복사됨', async () => {
    await t.page.locator(SHELL + ' .rows div', { hasText: /^붙인 글-5/ }).first().dblclick({ position: { x: 8, y: 8 } });
    await t.keys('Control+c');
    await t.same(() => t.page.evaluate(() => navigator.clipboard.readText()), '붙인', '복사한 글이 달라요');
  });
  await t.check('방향키와 지우기: 앞에 친 명령을 불러와 고쳐 돌림', async () => {
    await type(t, echo('다시-' + plus(3, 3)));
    await says(t, '다시-6');
    await t.keys('ArrowUp');
    for (let i = 0; i < 3; i++) await t.keys('Backspace');
    await t.page.keyboard.type(WIN ? '4)"' : '4))');
    await t.keys('Enter');
    await says(t, '다시-7');
  });
}

/// 멈춘 명령 뒤에 빈 명령 줄이 나올 때까지. 도는 동안 친 글자는 윈도우가 버리는데, 앞쪽 몇 자가 새 줄에 남기도 해서 사람처럼 지운다.
async function back(t) {
  const left = async () => (await t.text(SHELL)).split('TTL=').at(-1).match(/^[^]*PS [^>]*>([^]*)$/)?.[1].trim();
  await t.until(async () => await left() !== undefined, '멈춘 뒤 명령을 받을 줄이 나오지 않아요', 15);
  if (await left()) {
    await t.press(SHELL);
    await t.keys('Control+c');
  }
  await t.until(async () => await left() === '', '명령 줄에 남은 글자가 지워지지 않아요');
}

async function stopping(t) {
  for (const [name, stop] of [['Ctrl+C', () => t.keys('Control+c')], ['실행 중단 단추', () => t.press('.terminal ' + does('term-interrupt'))]]) {
    await t.check(`${name}: 도는 명령이 멈추고, 다음 명령을 받음`, async () => {
      await type(t, SLEEP);
      if (WIN) await says(t, 'TTL=');
      await type(t, echo(name.length + '-아직'));   // 도는 동안에는 답이 없다
      await stop();
      if (WIN) await back(t);
      await type(t, echo(name.length + '-멈춤-' + plus(4, 4)));
      await says(t, name.length + '-멈춤-8');
    });
  }
}

async function many(t, line) {
  await t.check('여러 개 열기: 저마다 제 글이 남고, 탭으로 오갈 수 있음', async () => {
    await fresh(t);
    await type(t, echo('둘째-' + plus(5, 5)));
    await says(t, '둘째-10');
    const all = await tabs(t);
    if (all.length !== 4 || new Set(all).size !== 4) throw Error('탭 이름으로 가릴 수 없어요: ' + all);
    await t.press(TABS + 'button', { nth: 2 });
    await says(t, '붙인 글-5');
    if ((await t.text(SHELL)).includes('둘째-10')) throw Error('다른 터미널의 글이 섞여요');
    await t.press(TABS + 'button >> text=작업 출력');
    await t.sees(WORK + ' code >> text=node --version');
    await t.press(TABS + 'button', { nth: 3 });
    await says(t, '둘째-10');
  });
  await t.check('화면을 다시 연 뒤: 열어 둔 터미널이 그대로 이어짐', async () => {
    await t.reload();
    await open(t, line, 'terminal');
    await t.press(TABS + 'button', { nth: 3 });
    await says(t, '둘째-10');
    await type(t, echo('이어서-' + plus(6, 6)));
    await says(t, '이어서-12');
    // 먼저 누른 탭을 늦게 도착한 새로고침 복원이 작업 출력으로 되돌리지 않아야 한다.
    await nap(700);
    if (!(await t.count(SHELL)) || (await t.text(TABS + 'button.chosen')) !== (await tabs(t))[3]) throw Error('방금 고른 두 번째 터미널이 닫혔어요');
    await says(t, '이어서-12');
  });
  await t.check('긴 출력: 끝까지 보이고, 위로 올리면 처음부터 있음', async () => {
    await type(t, WIN ? '1..3000' : 'seq 1 3000');
    await says(t, '\n3000');
    const pre = t.page.locator(SHELL), low = () => pre.evaluate(p => p.scrollHeight - p.clientHeight - p.scrollTop < 40);
    await t.until(low, '새 글을 따라 내려가지 않아요');
    if (!/\n1\n2\n3\n/.test(await pre.evaluate(p => p.innerText))) throw Error('처음 글이 사라졌어요');
    await pre.hover();
    await t.page.mouse.wheel(0, -4000);
    await t.until(async () => !(await low()), '위로 올라가지 않아요');
    await t.page.keyboard.type(' ');
    await t.until(low, '치기 시작했는데 맨 아래로 오지 않아요');
    await t.keys('Backspace');
  });
}

async function size(t) {
  const wide = async () => {
    const mark = Math.random().toString(36).slice(2, 6);
    await type(t, echo(`${mark}=` + (WIN ? '$($Host.UI.RawUI.WindowSize.Width)' : '$(stty size | cut -d" " -f2)')));
    return +(await t.until(async () => new RegExp(mark + '=(\\d+)').exec(await t.text(SHELL)), '크기를 알 수 없어요'))[1];
  };
  await t.check('창 크기를 바꾸면: 터미널 안의 프로그램이 새 너비를 앎', async () => {
    const before = await wide();
    await t.size(1500, 900);
    const after = await t.until(async () => { const n = await wide(); return n > before && n; }, '넓혀도 너비가 그대로예요', 15);
    const cell = await t.page.locator(SHELL).evaluate(p => Math.floor(p.clientWidth / parseFloat(getComputedStyle(p).getPropertyValue('--cell'))));
    if (after !== cell) throw Error(`보이는 너비(${cell})와 프로그램이 아는 너비(${after})가 달라요`);
    await t.size(1180, 780);
  });
  await t.check('Ctrl+F6: 터미널에서 나와, 보고 있던 터미널의 탭 단추로 감', async () => {
    await t.press(SHELL);
    await t.keys('Control+F6');
    await t.same(() => t.page.locator(TABS + '.chosen').evaluate(b => b.getRootNode().activeElement === b), true, '탭 단추로 가지 않아요');
  });
}

async function kinds(t) {
  await t.check('터미널 종류 고르기: 저마다 열리고 명령이 돎', async () => {
    await t.press(FOOT + does('term-shells'));
    await t.sees('.sheet ' + does('term-new') + '[data-shell]');
    const all = await t.page.locator('.sheet ' + does('term-new') + '[data-shell]').evaluateAll(l => l.map(b => b.dataset.shell));
    if (!all.length) throw Error('고를 것이 없어요');
    await t.keys('Escape');
    for (const id of all) {
      const n = (await tabs(t)).length;
      await t.press(FOOT + does('term-shells'));
      await t.press('.sheet ' + does('term-new', { shell: id }));
      await t.until(async () => (await tabs(t)).length === n + 1, '새 터미널이 생기지 않아요');
      await t.sees(SHELL);
      const began = Date.now();
      await type(t, SUM[id] || 'echo kind-$((40+4))');
      await says(t, id === 'cmd' ? '44' : 'kind-44', 90).catch(async e => { throw Error(`${id}: ${e.message}\n몸통이 받은 글: ${await heard(t)}`); });
      console.log(`     ${id}: 첫 답까지 ${Date.now() - began}ms`);
      await close(t);
    }
  }, { seconds: 200 });
}

/// 가장 최근에 쓴 터미널에서 나온 글. 화면이 못 그린 것인지, 껍데기가 말이 없는 것인지 가른다.
const heard = async t => {
  const [last] = (await t.get('/term')).terms;
  return JSON.stringify({ shell: last.shell, alive: last.alive, data: (await t.get(`/term/${last.id}?since=0&wait=0`)).data.slice(-300) });
};

/// 보고 있는 터미널을 닫는다.
async function close(t) {
  const n = (await tabs(t)).length;
  await t.press(FOOT + does('term-stop'));
  await t.press('.sheet ' + does('stop-term'));
  await t.until(async () => (await tabs(t)).length === n - 1, '탭이 사라지지 않아요');
}

const port = (t, n) => t.page.locator('.sheet ' + does('port'), { hasText: String(n) });

/// 끄고 나면 목록이 다시 뜬다. 거기에서 빠진 것을 보고 닫는다.
async function stopped(t, n) {
  await t.until(async () => !(await up(n)), '서버가 꺼지지 않아요', 15);
  await t.sees('.sheet >> text=열린 포트');
  await t.gone(port(t, n));
  await t.keys('Escape');
  await t.gone('.sheet');
}

async function ports(t, line, DEV) {
  await t.check('이 폴더의 명령: 누르면 새 터미널에서 그 명령이 돎', async () => {
    await t.press(FOOT + does('term-shells'));
    await t.press('.sheet ' + does('term-new') + ' >> text=dev');
    await says(t, `켜짐 http://localhost:${DEV}`, 40);
  });
  await t.check('터미널에 나온 주소: 누르면 브라우저로 열림', async () => {
    await t.outside(() => t.press(SHELL + ` a >> text=http://localhost:${DEV}`), RegExp('localhost:' + DEV));
  });
  await t.check('열린 포트: 터미널에서 켠 서버가 나오고, 브라우저로 열 수 있음', async () => {
    await t.press(FOOT + does('term-ports'));
    await t.press(port(t, DEV));
    await t.outside(() => t.press('.sheet a >> text=브라우저로 열기'), RegExp('localhost:' + DEV));
    if (await t.count('.sheet')) await t.keys('Escape');
  });
  await t.check('열린 포트에서 끄기: 서버가 꺼지고 목록에서 빠짐', async () => {
    await t.press(FOOT + does('term-ports'));
    await t.press(port(t, DEV));
    await t.press('.sheet ' + does('stop-port'));
    await stopped(t, DEV);
  });
}

/// 터미널이 아닌 곳에서 켠 서버.
async function others(t, line, AI, OTHER) {
  await t.check('AI 가 켠 서버: 그 일의 이름표와 함께 나오고, 끌 수 있음', async () => {
    const work = await t.give('미리 보기 서버 켜기', { want: 'run' });
    await t.until(() => up(AI), '서버가 켜지지 않아요', 30);
    await open(t, work, 'terminal');
    await t.press(FOOT + does('term-ports'));
    await t.same(async () => /작업 #\d+/.test(await port(t, AI).innerText()), true, '어느 일이 켰는지 나오지 않아요');
    await t.press(port(t, AI));
    await t.press('.sheet ' + does('stop-port'));
    await stopped(t, AI);
    await open(t, line, 'terminal');
  });
  await t.check('plop 이 켜지 않은 서버: 끌지 한 번 더 묻고, 취소하면 그대로, 끄기를 누르면 꺼짐', async () => {
    const own = ground(t, '다른 가게');
    mkdirSync(own, { recursive: true });
    const other = spawn('node', [join(own, '..', '가게 서버', 'server.js'), String(OTHER)], { cwd: own, stdio: 'ignore' });
    try {
      await t.until(() => up(OTHER), '점검용 서버가 켜지지 않아요', 20);
      await t.press(FOOT + does('term-ports'));
      await t.press(port(t, OTHER));
      await t.press('.sheet ' + does('end-port'));
      await t.sees('.sheet >> text=plop 이 실행한 프로그램이 아니에요');
      await t.press('.sheet .text >> text=취소');
      if (!(await up(OTHER))) throw Error('취소했는데 꺼졌어요');
      await t.keys('Escape');
      await t.press(FOOT + does('term-ports'));
      await t.press(port(t, OTHER));
      await t.press('.sheet ' + does('end-port'));
      await t.press('.sheet ' + does('stop-port'));
      await stopped(t, OTHER);
    } finally { other.kill(); }
  });
}

async function ending(t, LAST) {
  await t.check('터미널 종료: 취소하면 그대로, 종료하면 도는 서버까지 꺼지고 탭이 사라짐', async () => {
    await fresh(t);
    await type(t, 'node server.js ' + LAST);
    await t.until(() => up(LAST), '서버가 켜지지 않아요', 20);
    await t.press(FOOT + does('term-stop'));
    await t.press('.sheet .text >> text=취소');
    await t.gone('.sheet');
    if (!(await up(LAST))) throw Error('취소했는데 꺼졌어요');
    await close(t);
    await t.until(async () => !(await up(LAST)), '터미널을 닫았는데 서버가 남아 있어요', 15);
  });
  await t.check('exit 로 끝내기: 종료됨이라고 나오고 더 치지 못하며, 다른 탭에 다녀오면 걷힘', async () => {
    await fresh(t);
    const n = (await tabs(t)).length;
    await type(t, 'exit');
    await t.until(async () => /^종료됨/.test(await t.text(STATUS)), '끝났다고 알리지 않아요', 15);
    await t.same(() => t.page.locator('#command').isDisabled(), true, '끝난 터미널에 칠 수 있어요');
    await t.press(TABS + 'button >> text=작업 출력');
    await t.until(async () => (await tabs(t)).length === n - 1, '끝난 터미널이 남아 있어요');
  });
}

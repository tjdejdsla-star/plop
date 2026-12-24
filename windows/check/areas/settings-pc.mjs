// 설정 › PC: 잠깐 멈추기, 깨워 두기, 켜고 끄기, 터미널에서 쓰기, 백업, 보관한 스레드, 문제 한 줄.
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { asInstalled } from '../installed.mjs';
import { WIN } from '../hand.mjs';
import { copied, flip, lit, open, row, s3, said, toggle } from '../settings.mjs';

export const title = '설정 › PC';
const NODE = process.execPath;

export async function run(t) {
  asInstalled(t);
  const flag = join(t.plop.box, '켜짐');
  // 표시 파일이 있으면 켜진 것으로 치는 프로그램 둘. 하나는 켜고 끄고, 하나는 정리만 한다
  const step = (code, ...more) => [NODE, '-e', code, flag, ...more];
  await t.start({
    config: {
      controls: [
        { id: 'music', label: '음악 서버', check: { command: step('process.exit(require("fs").existsSync(process.argv[1])?0:1)') }, actions: {
          start: { label: '켜기', steps: [step('require("fs").writeFileSync(process.argv[1],"1")')] },
          stop: { label: '끄기', confirm: true, steps: [step('require("fs").rmSync(process.argv[1])')] },
        } },
        { id: 'tidy', label: '임시 파일', check: { port: 9 }, actions: {
          small: { label: '조금 정리', steps: [step('require("fs").writeFileSync(process.argv[1]+"-정리",process.argv[2])', '조금')] },
          all: { label: '모두 정리', steps: [step('require("fs").writeFileSync(process.argv[1]+"-정리",process.argv[2])', '모두')] },
        } },
      ],
    },
  });
  await pause(t);
  await awake(t);
  await controls(t, flag);
  await terminal(t);
  await backup(t);
  await archive(t);
  await problems(t);
  await find(t);
}

async function pause(t) {
  const name = '잠깐 멈추기', stopped = async () => (await t.state()).worker === 'paused';
  await t.check('잠깐 멈추기: 켜면 새로 맡긴 일이 시작되지 않고 홈의 그 줄이 까닭을 말함. 끄면 이어서 함', async () => {
    try {
      await open(t, 'mac');
      await flip(t, 'mac', name, true, stopped);
      const line = await t.give('멈춘 동안 맡긴 일', { want: 'run' });
      await new Promise(ok => setTimeout(ok, 3000));
      await t.same(async () => (await t.threads()).find(l => l.id === line.id).state, '기다림', '멈췄는데 일을 시작했어요');
      await t.reload();
      await t.sees(/멈춤이 풀리면 시작/);
      await open(t, 'mac');
      await flip(t, 'mac', name, false, stopped);
      await t.phase(line.id, 'new');
    } finally {
      await t.post('/worker', { action: 'resume' });   // 여기서 틀려도 뒤의 점검은 도는 채로
    }
  }, { seconds: 90 });
}

async function awake(t) {
  const KEEP = '일하는 동안 PC 깨워 두기', ALWAYS = 'plop 켜진 동안 늘 깨워 두기';
  const now = key => async () => (await t.get('/awake'))[key];
  await t.check('깨워 두기: 늘 깨워 두기를 켜고 끔. 다시 읽어도 그대로', async () => {
    await open(t, 'mac', true);
    await flip(t, 'mac', ALWAYS, true, now('always'), true);
    await t.until(now('holding'), '정말 깨워 두지 않아요', 20);
    await flip(t, 'mac', ALWAYS, false, now('always'), true);
    await t.until(async () => !(await now('holding')()), '끈 뒤에도 깨워 두고 있어요', 20);
  }, { seconds: 90 });
  await t.check('깨워 두기: 일하는 동안 깨워 두기를 끄면 아래 줄도 사라지고, 켜면 다시 나옴', async () => {
    await open(t, 'mac', true);
    await flip(t, 'mac', KEEP, false, now('on'), true);
    await t.gone(row(ALWAYS));
    await flip(t, 'mac', KEEP, true, now('on'), true);
    await t.sees(row(ALWAYS));
  });
  await t.check('깨워 두기: 맡긴 일이 도는 동안만 정말 깨워 둠', async () => {
    t.acts([{ when: '오래', do: [{ wait: 14 }, { end: '요약: 끝냈어요.\n파일: 없음' }] }]);
    const line = await t.give('오래 걸리는 일', { want: 'run' });
    await t.until(now('holding'), '일하는 동안 깨워 두지 않아요', 20);
    await t.phase(line.id, 'new', 60);
    await t.until(async () => !(await now('holding')()), '일이 끝난 뒤에도 깨워 두고 있어요', 20);
  }, { seconds: 120 });
}

async function controls(t, flag) {
  const on = () => existsSync(flag), music = toggle('음악 서버');
  await t.check('켜고 끄기: 켜면 바로 켜지고, 끌 때는 한 번 물음. 취소하면 그대로, 끄기를 누르면 꺼짐', async () => {
    await open(t, 'mac');
    await t.press(music);
    await t.until(on, '정말 켜지지 않았어요');
    await t.same(() => t.attr(music, 'aria-checked'), 'true', '켜진 것으로 보이지 않아요');
    await t.press(music);
    await t.press(s3('ctlno'));
    await t.sees(music);
    if (!on()) throw Error('취소했는데 꺼졌어요');
    await t.press(music);
    await t.press(s3('ctlok'));
    await t.until(() => !on(), '끄기를 눌렀는데 꺼지지 않았어요');
    await t.same(() => t.attr(music, 'aria-checked'), 'false', '꺼진 것으로 보이지 않아요');
  });
  await t.check('켜고 끄기: 할 일이 여럿인 것은 고르는 칸에서 하나씩 골라 함', async () => {
    const did = flag + '-정리', pick = `${row('임시 파일')} select`;
    await open(t, 'mac', true);
    for (const [label, word] of [['조금 정리', '조금'], ['모두 정리', '모두']]) {
      await t.page.locator(pick).selectOption({ label });
      await t.until(() => existsSync(did) && readFileSync(did, 'utf8') === word, `"${label}" 이 돌지 않았어요`);
      await t.until(async () => !(await t.get('/controls')).controls.some(c => c.busy), '끝나지 않아요');
    }
  });
}

async function terminal(t) {
  const name = '터미널에서 plop 쓰기', cli = () => t.get('/cli');
  await t.check('터미널에서 plop 쓰기: 켜면 plop 명령이 정말 되고, 끄면 사라짐', async () => {
    await open(t, 'mac', true);
    await flip(t, 'mac', name, true, async () => (await cli()).installed, true);
    const { path, target } = await cli();
    if (!existsSync(path)) throw Error(`명령이 없어요: ${path}`);
    const run = spawnSync(target, ['터미널에서 맡긴 일'], { env: t.plop.env, encoding: 'utf8', timeout: 30000 });
    if (run.status !== 0) throw Error(`명령이 안 돼요: ${run.stdout}${run.stderr}${run.error || ''}`);
    await t.until(async () => (await t.threads()).some(l => /터미널에서 맡긴 일/.test(l.title + l.sub)) || /\d/.test(run.stdout), '맡긴 일이 없어요');
    await flip(t, 'mac', name, false, async () => (await cli()).installed, true);
  }, { seconds: 90 });
  await t.check('다른 AI 에서 plop 에 맡기기: 누르면 붙여 넣을 몇 줄이 복사됨', async () => {
    await open(t, 'mac', true);
    await t.press(s3('aihand'));
    await said(t, /복사했어요/);
    const text = await copied(t);
    if (!/plop wait/.test(text) || /Mac/.test(text)) throw Error(`복사한 글이 맞지 않아요: ${text}`);
  });
}

async function backup(t) {
  const shelf = join(t.plop.data, 'backups'), zips = () => (existsSync(shelf) ? readdirSync(shelf).filter(n => n.endsWith('.zip')) : []);
  await t.check('백업: 만들기를 누르면 압축 파일이 생기고, 목록에서 내려받을 수 있음', async () => {
    await open(t, 'mac', true);
    await t.press(s3('bkmake'));
    await said(t, /백업을 만들었어요/);
    await t.until(() => zips().length === 1, '백업 파일이 생기지 않았어요');
    const link = '#wdS a[href*="/backup/"]';
    await t.sees(link);
    const file = await t.download(() => t.press(link));
    const bytes = readFileSync(file);
    if (bytes.length !== statSync(join(shelf, zips()[0])).size || bytes.subarray(0, 2).toString() !== 'PK') throw Error('받은 파일이 만든 백업과 달라요');
    if (!bytes.includes(Buffer.from('plop.db'))) throw Error('백업에 기록이 들어 있지 않아요');
  });
  await t.check('백업: 여섯 번 만들어도 최근 다섯 개만 남음', async () => {
    for (let i = 0; i < 5; i++) {
      await open(t, 'mac', true);
      await t.press(`${s3('bkmake')}:text-is("만들기")`);
      await t.until(async () => (await t.get('/backup')).busy === false && !(await t.count(`${s3('bkmake')}[disabled]`)), '만들기가 끝나지 않아요');
      await new Promise(ok => setTimeout(ok, 1100));   // 이름이 초로 갈린다
    }
    await t.until(() => zips().length === 5, () => `다섯 개가 아니에요: ${zips().length}`);
    await t.same(() => t.count('#wdS a[href*="/backup/"]'), 5, '목록이 다섯 줄이 아니에요');
  });
}

async function archive(t) {
  await t.check('보관한 스레드: 보관한 것이 보이고, 꺼내기를 누르면 목록으로 돌아옴', async () => {
    t.acts([]);
    const line = await t.give('보관할 일');
    await t.post(`/threads/${line.id}/archive`, { on: true });
    await t.reload();
    await open(t, 'mac', true);
    await t.press(s3('arcopen'));
    await t.press(s3('arcout', { v: line.id }));
    await said(t, /꺼냈어요/);
    await t.gone(s3('arcout', { v: line.id }));
    await t.until(async () => (await t.threads()).some(l => l.id === line.id), '목록에 돌아오지 않았어요');
    await t.press(s3('hpback'));
    await t.sees('#wdS .s3h:text-is("PC")');
  });
}

async function problems(t) {
  const words = () => t.text('#wdS'), file = join(t.plop.data, 'config.json');
  const shown = what => t.until(async () => (await t.get('/diag'), what.test(await words())), `화면에 보이지 않아요: ${what}`);
  const gone = what => t.until(async () => (await t.get('/diag'), !what.test(await words())), `고친 뒤에도 남아 있어요: ${what}`);
  const DISK = /디스크가 .+GB 남았어요/, BROKEN = /설정 파일.+읽지 못해/;
  if (WIN) await t.check('문제 한 줄: 디스크가 모자라면 맨 위에 보이고, 넉넉해지면 걷힘', async () => {
    const was = readFileSync(file, 'utf8');
    writeFileSync(file, JSON.stringify({ ...JSON.parse(was), prefs: { disk_low_gb: 1e9 } }));
    await open(t, 'mac');
    await shown(DISK);
    writeFileSync(file, was);
    await gone(DISK);
  });
  else t.cannot('디스크가 모자랄 때의 문제 한 줄', '남은 디스크를 재는 것이 윈도우에만 있어요');
  await t.check('문제 한 줄: 설정 파일이 깨지면 맨 위에 까닭이 보이고, 고치면 걷힘', async () => {
    const was = readFileSync(file, 'utf8');
    try {
      writeFileSync(file, '{ 깨진');
      await open(t, 'mac');
      await shown(BROKEN);
    } finally {
      writeFileSync(file, was);
    }
    await gone(BROKEN);
  });
}

async function find(t) {
  await t.check('설정 찾기: 적으면 그 줄이 나오고, 윈도우에 없는 Mac 의 권한은 나오지 않음. Google 은 AI 화면으로 감', async () => {
    const box = '.settings-rail .s3find', rows = () => t.text('.settings-rail .s3fr');
    await open(t, 'mac');
    for (const word of ['손쉬운 사용', '화면 기록', '파일 및 폴더']) {
      await t.write(box, '깨워');
      await t.until(async () => /깨워 두기/.test(await rows()), '있는 설정이 나오지 않아요');
      await t.write(box, word);
      await t.until(async () => !/깨워 두기/.test(await rows()), '적은 말대로 바뀌지 않아요');
      if ((await rows()).includes(word)) throw Error(`눌러도 갈 곳이 없는 것이 나와요: ${word}`);
    }
    await t.write(box, '구글');
    await t.press('.settings-rail .s3fr >> text=Google 캘린더');
    await t.sees('#wdS [data-s3=linkgo][data-v=calendar]');
  });
}

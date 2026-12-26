// 검토 창과 터미널의 점검이 함께 쓰는 것: 결과를 띄우고, 갈래를 고르고, git 저장소를 만든다.
import { execFileSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { does, WIN } from './hand.mjs';

/// 빨간 그림과 파란 그림(png, 39×84)
export const RED = 'iVBORw0KGgoAAAANSUhEUgAAACcAAABUCAIAAACOd7kNAAAAQUlEQVR4nO3NMQ0AAAgDsAlDCf6DDlzw0KR/M133YrVarVar1Wq1Wq1Wq9VqtVqtVqvVarVarVar1Wq1Wq3Wp+sCNsX/369xccEAAAAASUVORK5CYII=';
export const BLUE = 'iVBORw0KGgoAAAANSUhEUgAAACcAAABUCAIAAACOd7kNAAAAQElEQVR4nO3NMQ0AAAgDsAlDGIrRgQsemvRvquderFar1Wq1Wq1Wq9VqtVqtVqvVarVarVar1Wq1Wq1Wq9X6dF0ZzH/lMK0MbgAAAABJRU5ErkJggg==';

/// 이어서 부탁한 것이 끝날 때까지. 보고 있던 스레드면 바로 본 것이 되기도 한다.
export const settled = (t, line) => t.until(async () => ['new', 'done'].includes((await t.threads()).find(l => l.id === line.id)?.phase), '이어서 부탁한 일이 끝나지 않아요', 40);

/// AI 가 결과를 두는 폴더.
export const drafts = t => join(t.plop.work, '작업실', 'drafts');

/// 화면 구성에서 보기 방식을 고른다: simple 간단히(처음 쓰는 사람), expert 자세히.
export async function view(t, how) {
  await t.press('#bar ' + does('layout'));
  await t.press('.sheet ' + does('view', { v: how }));
  await t.keys('Escape');
  await t.gone('.sheet');
}

/// 검토 창을 편다. 결과가 와도 저절로 열리지 않고, 다른 스레드로 옮기면 접힌다.
export async function beside(t) {
  await t.gone('#messages .empty.busy');
  if (await t.count('#shell.no-inspector')) await t.press('.panels ' + does('inspector'));
  await t.sees('#inspect');
}

/// 왼쪽 목록에서 그 스레드를 열고, 그 결과를 검토 창에 띄운다.
export async function open(t, line, tab = 'preview') {
  if (await t.count('.sheet')) await t.keys('Escape');
  await t.press('#rail ' + does('main'));
  await t.sees('#tree .leaf');
  // 다른 일이 끝날 때마다 차례가 바뀌어 열 줄 밑으로 내려갈 수 있다. 먼저 모두 펼쳐 둔다
  for (const more = '#tree ' + does('more-threads') + '[aria-expanded=false]'; await t.count(more);) await t.press(more);
  await t.press('#tree ' + does('thread', { id: line.id }));
  await t.sees('#messages h1');
  await beside(t);
  await t.press('#inspect-tabs ' + does('inspect-tab', { tab }));
  await t.same(() => t.attr('#inspect-tabs ' + does('inspect-tab', { tab }), 'aria-pressed'), 'true', '갈래가 골라지지 않아요');
}

/// 검토 창에 그 글이 보일 때까지.
export const reads = (t, words, seconds) => t.sees(`#output >> text=${words}`, seconds);

/// 파일들을 한 폴더에 적는다: { '이름': '글' }
export function place(folder, files) {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, name)), { recursive: true });
    writeFileSync(join(folder, name), text);
  }
  return folder;
}

export const git = (folder, ...args) => execFileSync('git', ['-C', folder, '-c', 'user.name=plop', '-c', 'user.email=plop@example.com', '-c', 'commit.gpgsign=false', ...args], { encoding: 'utf8' });

/// 그 파일들이 첫 커밋으로 든 git 저장소.
export function repo(folder, files) {
  place(folder, files);
  git(folder, 'init', '-q', '-b', 'main');
  git(folder, 'add', '-A');
  git(folder, 'commit', '-qm', '처음');
  return folder;
}

const home = t => (WIN ? join(homedir(), 'plop-check') : join(t.plop.box, 'home'));

/// 맡길 폴더를 새로 둘 자리. plop 은 임시 폴더 안의 것을 일할 곳으로 치지 않아 홈 아래에 둔다.
export function ground(t, name) {
  const at = join(home(t), name);
  rmSync(at, { recursive: true, force: true });
  return at;
}

/// 사람이 폴더 찾기에서 고른 것과 같은 꼴. 맡길 때 folder 로 준다.
export async function chosen(t, folder) {
  const row = (await t.post('/workfolders', { text: `"${WIN ? folder : folder.replace(home(t), '~')}"` })).items[0];
  if (!row) throw Error('폴더를 알아보지 못했어요: ' + folder);
  return { path: row.path, stamp: row.stamp };
}

// 검토 창과 터미널의 점검이 함께 쓰는 것: 결과를 띄우고, 갈래를 고르고, git 저장소를 만든다.
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { does } from './hand.mjs';

/// AI 가 결과를 두는 폴더.
export const drafts = t => join(t.plop.work, '작업실', 'drafts');

/// 화면 구성에서 보기 방식을 고른다: simple 간단히(처음 쓰는 사람), expert 자세히.
export async function view(t, how) {
  await t.press('#bar ' + does('layout'));
  await t.press('.sheet ' + does('view', { v: how }));
  await t.keys('Escape');
  await t.gone('.sheet');
}

/// 왼쪽 목록에서 그 스레드를 연다. 검토 창에는 그 결과가 뜬다.
export async function open(t, line, tab = 'preview') {
  if (await t.count('.sheet')) await t.keys('Escape');
  await t.press('#rail ' + does('main'));
  await t.press('#tree ' + does('thread', { id: line.id }));
  await t.sees('#messages h1');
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

/// 사람이 폴더 찾기에서 고른 것과 같은 꼴. 맡길 때 folder 로 준다.
export async function chosen(t, folder) {
  const row = (await t.post('/workfolders', { text: folder })).items[0];
  if (!row) throw Error('폴더를 알아보지 못했어요: ' + folder);
  return { path: row.path, stamp: row.stamp };
}

// 리눅스에서도 설치 파일로 깐 plop 처럼 돌게 한다. 새 판 받기, 지우기, 터미널 명령은 깔린 plop 에만 있다. 윈도우는 정말 깔린 것을 쓴다.
import { copyFileSync, linkSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { WIN } from './plop.mjs';

/// 실행 파일 곁에 지우는 프로그램과 plop 명령이 있는 폴더를 만들고, 거기의 것을 켜게 한다.
/// 지우는 프로그램은 흉내다: 받은 말을 곁의 '지움' 에 적고 plop 을 끈다. 그 자리를 돌려준다.
export function asInstalled(t) {
  if (WIN) return '';
  const { exe, box } = t.plop, dir = box + '-app';
  const put = (from, to) => { try { linkSync(from, to); } catch { copyFileSync(from, to); } };
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(join(dir, 'bin'), { recursive: true });
  put(exe, join(dir, 'plop-core'));
  put(join(dirname(exe), 'plop-cli'), join(dir, 'bin', 'plop'));
  writeFileSync(join(dir, 'uninstall.exe'), '#!/bin/sh\necho "$@" > "$(dirname "$0")/지움"\nkill $PPID\n', { mode: 0o755 });
  t.plop.exe = join(dir, 'plop-core');
  return join(dir, '지움');
}

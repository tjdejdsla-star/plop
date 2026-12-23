// 판 번호만 하나 높인 실행 파일을 만든다. 업데이트를 정말 받아 깔아 보는 점검(shell/8-update.ps1)에만 쓴다.
//   node next.mjs <지금 판> <plop.exe> <높인 것을 둘 자리>   높인 판 번호를 찍는다
// 다시 짓지 않고 담긴 글의 숫자만 바꾸므로 글자 수가 같아야 한다.
import { readFileSync, writeFileSync } from 'node:fs';

const [version, from, to] = process.argv.slice(2);
const next = version.replace(/\d$/, d => (+d + 1) % 10);
const exe = readFileSync(from);
let changed = 0;
for (const code of ['latin1', 'utf16le']) {
  const [was, now] = [version, next].map(v => Buffer.from(v, code));
  for (let at = -1; (at = exe.indexOf(was, at + 1)) >= 0; changed++) now.copy(exe, at);
}
if (!changed || next <= version) throw Error(`판 번호를 높이지 못했어요: ${version} → ${next}, ${changed} 곳`);
writeFileSync(to, exe);
console.log(next);

// 여러 번의 장부(ledger.mjs 가 남긴 JSON)를 한 장의 표로 모은다: 해 본 것마다 몇 번 됐는지, 안 된 까닭, 못 본 것, 누르지 않은 단추.
//   node table.mjs <장부가 든 폴더> [표를 적을 파일.md]
import { appendFileSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { unpressed } from './ledger.mjs';

const [folder, file] = process.argv.slice(2);
const files = dir => readdirSync(dir).flatMap(n => { const p = join(dir, n); return statSync(p).isDirectory() ? files(p) : p.endsWith('.json') ? [p] : []; });
const books = files(folder).map(f => JSON.parse(readFileSync(f, 'utf8'))).filter(b => b.area && b.rows);
const areas = new Map();
for (const b of books) {
  const a = areas.get(b.area) || areas.set(b.area, { title: b.title, rounds: new Set(), rows: new Map(), left: new Map() }).get(b.area);
  a.rounds.add(b.round);
  for (const r of b.rows) {
    const row = a.rows.get(r.what) || a.rows.set(r.what, { ok: 0, why: new Set() }).get(r.what);
    r.ok ? row.ok++ : row.why.add(`${b.round}번째: ${r.why}`);
  }
  for (const l of b.left) a.left.set(l.what || l.button, l.why);
}
const cell = s => String(s).replaceAll('|', '\\|').replaceAll('\n', ' ');
const lines = ['| 화면 | 단추와 기능 | 된 번 | |', '|---|---|---|---|'];
let wrong = 0, whole = 0;
for (const [, a] of [...areas].sort()) for (const [what, r] of a.rows) {
  const fine = r.ok === a.rounds.size;
  whole++; if (!fine) wrong++;
  lines.push(`| ${a.title} | ${cell(what)} | ${r.ok}/${a.rounds.size} | ${fine ? '됨' : '**안 됨** ' + cell([...r.why].join(' / '))} |`);
}
const seen = Object.assign({}, ...books.map(b => b.seen)), used = Object.assign({}, ...books.map(b => b.used)), left = books.flatMap(b => b.left);
const missed = unpressed(seen, used, left);
lines.push('', '| 여기서 볼 수 없는 것 | 까닭 |', '|---|---|', ...[...areas].flatMap(([, a]) => [...a.left].map(([w, y]) => `| ${a.title}: ${cell(w)} | ${cell(y)} |`)));
lines.push('', `해 본 것 ${whole} 가지, 안 된 것 ${wrong}. 화면에 보인 단추 ${Object.keys(seen).length} 가지, 까닭 없이 누르지 않은 것 ${missed.length}.`, ...missed.map(n => `- ${n} "${seen[n]}"`));
console.log(lines.join('\n'));
if (file) appendFileSync(file, lines.join('\n') + '\n');
process.exitCode = wrong || missed.length ? 1 : 0;   // exit 로 끊으면 긴 표의 뒤가 기록에 적히지 않는다

// plop 의 단추와 기능을 사람처럼 하나씩 눌러 보고 됐는지 적는다. 쓰는 법은 windows/README.md 의 "Pressing every button".
//   node run.mjs --plop <실행 파일> [--area 홈파일,…] [--part 2/3] [--rounds 3] [--round 2] [--port 8790] [--out 폴더]
import { readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { Hand } from './hand.mjs';
import { Ledger } from './ledger.mjs';
import { Plop } from './plop.mjs';

const { values: o } = parseArgs({
  options: {
    plop: { type: 'string' }, area: { type: 'string' }, part: { type: 'string', default: '1/1' }, rounds: { type: 'string', default: '1' }, round: { type: 'string', default: '1' },
    port: { type: 'string', default: '8790' }, out: { type: 'string', default: join(tmpdir(), 'plop-check') },
  },
});
const all = readdirSync(new URL('areas', import.meta.url)).filter(f => f.endsWith('.mjs')).map(f => f.slice(0, -4)).sort();
const [nth, parts] = o.part.split('/').map(Number);   // 여러 기계가 나눠 할 때: 이름 차례로 하나씩 번갈아 가진다
const areas = o.area ? o.area.split(',') : all.filter((_, n) => n % parts === nth - 1);
let wrong = 0, done = 0;
for (let round = +o.round; round < +o.round + +o.rounds; round++) {
  for (const area of areas) {
    const { title, run, size } = await import(`./areas/${area}.mjs`);
    const ledger = new Ledger({ area, title, round, out: o.out });
    const t = new Hand(new Plop({ exe: o.plop, port: +o.port, box: join(o.out, 'box', area), ...size }), ledger);
    try {
      await run(t);
    } catch (e) {
      ledger.row('끝까지 돌기', 0, String(e.stack || e) + '\n' + t.plop.log());
    }
    await t.stop().catch(e => ledger.row('끄기', 0, String(e)));
    const bad = t.plop.wrongQueries();
    if (bad.length) ledger.row('자료를 묻는 말', 0, bad.slice(0, 3).join('\n'));
    ledger.save();
    wrong += ledger.wrong;
    done += ledger.rows.length;
    if (ledger.unpressed.length) console.log(`보였지만 누르지 않은 것 ${ledger.unpressed.length}:\n   ${ledger.unpressed.map(n => `${n}  "${ledger.seen[n]}"`).join('\n   ')}`);
  }
}
console.log(`해 본 것 ${done}, 안 된 것 ${wrong}`);
process.exit(wrong ? 1 : 0);

// 장부: 무엇을 해 봤고 됐는지, 어떤 단추가 보였고 눌렸는지를 모아 파일 하나로 남긴다.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export class Ledger {
  constructor({ area, title, round, out }) {
    Object.assign(this, { area, title, round, out, rows: [], left: [], seen: {}, used: {} });
    mkdirSync(out, { recursive: true });
  }

  /// 해 본 것 하나. why 가 있으면 안 된 것이다.
  row(what, ms, why = '') {
    this.rows.push({ what, ok: !why, ms: Math.round(ms), ...(why && { why }) });
    console.log(`${why ? '안 됨' : '  됨 '} [${this.title}] ${what} (${Math.round(ms)}ms)${why ? '\n      ' + why.replaceAll('\n', '\n      ') : ''}`);
  }

  /// 여기서는 해 볼 수 없는 것과 그 까닭. 표에 따로 적는다.
  cannot(what, why) {
    this.left.push({ what, why });
    console.log(`못 봄 [${this.title}] ${what}: ${why}`);
  }

  /// 화면의 눈(seen.js)이 적은 것을 더한다.
  add({ seen, used }) {
    Object.assign(this.seen, seen);
    Object.assign(this.used, used);
  }

  get wrong() { return this.rows.filter(r => !r.ok).length; }

  /// 보였는데 아무도 누르지 않은 것.
  get unpressed() { return Object.keys(this.seen).filter(n => !(n in this.used)).sort(); }

  save() {
    const { area, title, round, rows, left, seen, used } = this;
    writeFileSync(join(this.out, `${area}-${round}.json`), JSON.stringify({ area, title, round, rows, left, seen, used }, null, 1));
  }
}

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

  /// 보이지만 일부러 누르지 않는 단추: 표에 적을 말, 까닭, 단추 이름의 정규식. 까닭 없이 남은 단추는 표가 안 된 것으로 친다.
  leave(what, why, button) { this.left.push({ what, why, button: button.source }); }

  /// 화면의 눈(seen.js)이 적은 것을 더한다.
  add({ seen, used }) {
    Object.assign(this.seen, seen);
    Object.assign(this.used, used);
  }

  get wrong() { return this.rows.filter(r => !r.ok).length; }

  /// 보였는데 아무도 누르지 않은 것.
  get unpressed() { return unpressed(this.seen, this.used, this.left); }

  save() {
    const { area, title, round, rows, left, seen, used } = this;
    writeFileSync(join(this.out, `${area}-${round}.json`), JSON.stringify({ area, title, round, rows, left, seen, used }, null, 1));
  }
}

export function unpressed(seen, used, left) {
  const fine = left.filter(l => l.button).map(l => new RegExp(l.button));
  return Object.keys(seen).filter(n => !(n in used) && !fine.some(f => f.test(n))).sort();
}

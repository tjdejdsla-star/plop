// Chrome 에 plop 을 소개해 둔다. 진짜에서는 plop 이 사용자의 Chrome 폴더에 적지만(core/src/chrome/meet.rs),
// 시험하는 plop 은 cargo test 라 심부름꾼이 되지 못하므로 시험용으로 지은 plop-core 를 시험하는 plop 으로 보낸다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const NAME = 'app.plop.chrome';
const top = path.join(path.dirname(fileURLToPath(import.meta.url)), '../..');

/// 그 자료 폴더(profile)를 쓰는 Chrome 이 id 번호의 확장에게만 소개한다.
/// 심부름꾼은 그 plop 의 자료(data)에서 열쇠를 읽는다.
export function introduce(profile, base, id, data = path.join(profile, 'none')) {
  const built = execFileSync('cargo', ['build', '-q', '-p', 'plop-core', '--bin', 'plop-core', '--features', 'practice', '--message-format=json'], { cwd: top, maxBuffer: 1 << 28 });
  const plop = String(built).split('\n').filter((l) => l.includes('"executable":"')).map((l) => JSON.parse(l).executable).at(-1);
  const seat = path.join(profile, 'NativeMessagingHosts');
  fs.mkdirSync(seat, { recursive: true });
  const run = path.join(seat, 'plop.sh');
  fs.writeFileSync(run, `#!/bin/sh\nexport PLOP_URL='${base}' PLOP_DATA='${data}'\nexec '${plop}' "$@"\n`, { mode: 0o755 });
  fs.writeFileSync(path.join(seat, `${NAME}.json`), JSON.stringify({ name: NAME, description: 'plop', path: run, type: 'stdio', allowed_origins: [`chrome-extension://${id}/`] }));
  return plop;
}

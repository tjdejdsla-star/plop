// 폰 연결을 보는 점검들이 함께 쓰는 흉내(phone.py).
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { WIN } from './plop.mjs';

/// 흉내 중계와 폰. 파이썬은 윈도우에서 따로 말하지 않으면 한글을 다른 글자로 읽는다. say({ do: … }) 로 시키고 답을 받는다.
export function fakes(port) {
  const p = spawn(WIN ? 'python' : 'python3', [fileURLToPath(new URL('./phone.py', import.meta.url)), String(port)], { env: { ...process.env, PYTHONUTF8: '1' }, stdio: ['pipe', 'pipe', 'inherit'] });
  const lines = createInterface({ input: p.stdout })[Symbol.asyncIterator]();
  const next = async () => {
    const { value, done } = await lines.next();
    if (done) throw Error('폰 흉내가 꺼졌어요');   // 꺼진 것을 "폰이 못 들어왔다" 로 잘못 읽지 않게
    return JSON.parse(value);
  };
  return { up: next(), say: d => { p.stdin.write(JSON.stringify(d) + '\n'); return next(); }, stop: () => p.stdin.end() };
}

// 이 컴퓨터에서 plop 을 찾는다. plop 은 쓰던 포트가 막히면 그다음 자리로 간다.
// 빈 자리에 웹소켓으로 여러 번 부딪히면 Chrome 이 다음 것을 몇 초씩 늦추므로, 누가 듣고 있는 자리만 고른다.
export async function* near(first) {
  for (const port of [first, ...Array.from({ length: 20 }, (_, i) => 8787 + i).filter((p) => p !== first)]) {
    const there = await fetch(`http://127.0.0.1:${port}/chrome/meet`, { method: 'HEAD', mode: 'no-cors', signal: AbortSignal.timeout(3000) }).then(() => true, () => false);
    if (there) yield port;
  }
}

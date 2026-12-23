"""PDF 미리 보기가 드물게 안 그려지는 까닭을 찾는 임시 점검(까닭을 찾으면 지운다). 미리 보기 점검을 고쳐 PDF 만 여러 번 여는 점검을 만든다."""
from pathlib import Path

areas = Path("check/areas")
s = (areas / "review-kinds.mjs").read_text(encoding="utf-8")


def put(old, new):
    global s
    assert s.count(old) == 1, old
    s = s.replace(old, new)


put("  await files(t, lines);\n  await shots(t, lines[SHOTS]);\n  await unfinished(t);\n", "")
start = s.index("  await t.check('PDF 문서")
end = s.index("  for (const [name, tag] of [['안내 방송")
s = s[:start] + "  for (let i = 0; i < 8; i++) await look(t, lines, i);\n  return;\n" + s[end:]
s += r"""
async function look(t, lines, i) {
  const seen = [], began = Date.now(), at = () => Date.now() - began + 'ms ';
  const notes = {
    frameattached: f => seen.push(at() + '틀 붙음 ' + f.parentFrame()?.url().slice(-40)), framenavigated: f => seen.push(at() + '틀이 감 ' + f.url().slice(0, 90)), framedetached: f => seen.push(at() + '틀 떨어짐 ' + f.url().slice(0, 90)),
    request: r => seen.push(at() + '부탁 ' + r.url().slice(0, 110) + ' ' + JSON.stringify(r.headers()).slice(0, 300)),
    response: r => seen.push(at() + '답 ' + r.status() + ' ' + r.url().slice(0, 110) + ' ' + JSON.stringify(r.headers()).slice(0, 600)), requestfailed: r => seen.push(at() + '안 됨 ' + r.failure()?.errorText + ' ' + r.url().slice(0, 110)),
  };
  for (const [k, f] of Object.entries(notes)) t.page.on(k, f);
  await t.check('PDF ' + i, async () => {
    await open(t, lines['계약 문서 만들기']);
    await t.sees('#output iframe.pdf');
    const drawn = async () => (await red(t, '#output')) > 0.05;
    await t.until(drawn, '문서가 그려지지 않아요', 15).catch(async e => {
      const targets = await fetch('http://127.0.0.1:9333/json/list').then(r => r.json(), x => String(x));
      const got = await t.page.evaluate(async () => {
        const find = r => { for (const e of r.querySelectorAll('*')) { if (e.matches('iframe.pdf')) return e; const x = e.shadowRoot && find(e.shadowRoot); if (x) return x; } };
        const src = find(document).src, s = performance.now(), r = await fetch(src), b = await r.arrayBuffer();
        return [src, r.status, b.byteLength, Math.round(performance.now() - s), document.visibilityState, document.hasFocus()];
      }).catch(String);
      const later = await t.until(drawn, '더 기다려도 같음', 20).then(() => '더 기다리니 그려짐', x => x.message);
      await t.press(BAR + does('reload-panel'));
      const again = await t.until(drawn, '다시 불러와도 같음', 10).then(() => '다시 불러오면 그려짐', x => x.message);
      throw Error([e.message, later, again, JSON.stringify(got), JSON.stringify(targets).slice(0, 3000), ...seen].join('\n'));
    });
  });
  for (const [k, f] of Object.entries(notes)) t.page.off(k, f);
  if (i === 0) console.log('     ' + seen.filter(x => /file\?v|틀/.test(x)).join('\n     '));
  await open(t, lines['안내 글 쓰기']);
}
"""
(areas / "pdf-look.mjs").write_text(s, encoding="utf-8")

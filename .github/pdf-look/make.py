# review-kinds 를 베껴, plop 을 껐다 켤 때마다 PDF 를 처음 여는 점검(pdf-first)을 만든다.
import pathlib
areas = pathlib.Path('check/areas')
s = (areas / 'review-kinds.mjs').read_text(encoding='utf8')
a, b = s.index("  await page(t, lines['가게 화면 만들기']);"), s.index("/// 한 줄이 여러 일로 나뉘게")
s = s[:a] + """  const pdf = lines['계약 문서 만들기'], text = lines['안내 글 쓰기'], row = '#tree ' + does('thread', { id: pdf.id });
  const look = async (what, where = row) => {
    if (where === row) await open(t, text);
    const share = await t.redAlone(where, 12);
    console.log(`결과 ${what}: ${share > 0.02 ? '그려짐' : '회색'}`);
    if (share <= 0.02) await t.page.screenshot({ path: join(process.env.RUNNER_TEMP, 'press', 'shots', what.replace(/ /g, '-') + '.png') });
    return share > 0.02;
  };
  for (let n = 0; n < 12; n++) {
    await t.restart();
    await view(t, 'expert');
    if (!await look('처음 ' + n)) await look('처음 뒤 다시불러오기 ' + n, BAR + does('reload-panel'));
    await look('두번째 ' + n);
    await t.restart();
    await view(t, 'expert');
    await open(t, pdf);
    await t.sees('#output iframe.pdf');
    if (!await look('붙은채 연 뒤 ' + n)) await look('붙은채 뒤 다시불러오기 ' + n, BAR + does('reload-panel'));
  }
}

""" + s[b:]
(areas / 'pdf-first.mjs').write_text(s, encoding='utf8')

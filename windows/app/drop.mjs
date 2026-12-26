// 화면이 뜨기 앞의 물방울 그림(server/web/desktop/drop.css)을 다시 그린다. 홈의 물방울(live.js)의 모습을 고쳤을 때 한 번 돌린다: node windows/app/drop.mjs
// 그림의 한 변은 물방울 반지름의 384/208 배의 두 배다. 그림자까지 담고, 가장자리는 완전히 비친다.
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const { chromium } = createRequire(import.meta.url)(process.env.PW || 'playwright');
const desk = new URL('../../server/web/desktop/', import.meta.url);
const browser = await chromium.launch(), page = await browser.newPage();
await page.addScriptTag({ path: fileURLToPath(new URL('live.js', desk)) });
const draw = dark => page.evaluate(async dark => {
  const R = 208, half = 384, side = half * 2, unit = R / 62, wide = 1040, off = wide / 2 - half;   // 넉넉히 그린 뒤 가운데를 오린다
  const cv = Object.assign(document.createElement('canvas'), { width: wide, height: wide });
  const water = liveWater(), paint = waterGL(cv, () => {});
  document.body.append(cv);
  await paint.ready;
  water.still(wide / 2 / unit, wide / 2 / unit, 62);
  paint(water, { unit, dpr: 1, dark, paper: dark ? 29 : 255 });
  const gl = cv.getContext('webgl2'), dots = new Uint8Array(side * side * 4), flat = new ImageData(side, side);
  gl.readPixels(off, off, side, side, gl.RGBA, gl.UNSIGNED_BYTE, dots);
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) {
    const from = ((side - 1 - y) * side + x) * 4, to = (y * side + x) * 4, a = dots[from + 3];
    for (let i = 0; i < 3; i++) flat.data[to + i] = a ? Math.min(255, dots[from + i] * 255 / a) : 0;
    flat.data[to + 3] = a;
  }
  const out = new OffscreenCanvas(side, side);
  out.getContext('2d').putImageData(flat, 0, 0);
  const bytes = new Uint8Array(await (await out.convertToBlob({ type: 'image/webp', quality: 0.9 })).arrayBuffer());
  return btoa(Array.from(bytes, b => String.fromCharCode(b)).join(''));
}, dark);
const [light, dark] = [await draw(false), await draw(true)];
await browser.close();
writeFileSync(new URL('drop.css', desk), `/* 화면이 준비되기 앞에 자리를 지키는 물방울. 홈의 물방울을 찍은 그림이라 이어받을 때 티가 나지 않는다. 손으로 고치지 않는다(windows/app/drop.mjs) */
:host{--drop:url(data:image/webp;base64,${light})}
:host([data-theme=dark]){--drop:url(data:image/webp;base64,${dark})}
`);

// 확장을 깔면 저절로 열리는 연결 화면(extension/connect.html)을 찾고 찍는다.
import path from 'node:path';

export async function opened(chrome) {
  const is = (p) => p.url().endsWith('/connect.html');
  for (let i = 0; i < 80 && !chrome.pages().some(is); i += 1) await new Promise((ok) => setTimeout(ok, 250));
  const page = chrome.pages().find(is);
  await page.locator('#go').waitFor();
  return page;
}

export async function photo(page, name) {
  if (!process.env.SHOT) return;
  await page.setViewportSize({ width: 640, height: 640 });
  for (const colorScheme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme });
    await page.screenshot({ path: path.join(process.env.SHOT, `${name}-${colorScheme}.png`) });
  }
}

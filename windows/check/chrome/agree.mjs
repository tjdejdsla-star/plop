// 확장을 깔면 저절로 열리는 연결 화면(extension/connect.html)을 찾고 찍는다.
import path from 'node:path';

// 스토어에서 깐 것처럼 시험할 때의 공개 열쇠. 번호가 bpecfmeclanlenabbpenkmefidnefmgn 이 된다(chrome/mod.rs 의 STORE, 시험할 때)
export const SIGNED = 'MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA+XRxxPfTRDslPMhsExtarhDDqkPIUrWRyu9epJ1ASFV5qzI+x7B1nOvu7t195EzPJpO3nBxyHNJJC9Sxw5F9XKlOz4T1A6WX4AqEUnKIAApjwiLxLuW/OtrySh6Zm++Bnqvv2HNiD4Qj7t9lqBKCl14ZBCOycTUq4ZDneIXsv4UA5TBcxTdN7wKIYrhJ692RCyDF0mf/sR9HlNsie/XV5qOXDqP9hytSrQb17obIYH90/3rqj7/Y2ImJb/jjTB8qMbRi8HXIz5mYAp2+gbTVh1x3iDL+VckwOlRPUWYKOEnG1AGh10pmftcbGobcM5vElsC8zdajrlMHd+zkpTRSzwIDAQAB';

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

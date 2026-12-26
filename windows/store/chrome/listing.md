# Chrome 웹 스토어에 적는 것

개발자 대시보드(https://chrome.google.com/webstore/devconsole)의 칸 차례대로다. 이름과 짧은 설명은 묶음 안의 `_locales` 에서 온다.
적힌 것과 확장이 하는 일이 다르면 심사에서 걸리므로, 확장이 다루는 정보나 권한이 바뀌면 이 글과 `site/privacy.html` 을 함께 고친다.

## 스토어 등록정보

- 카테고리: 도구 (Tools)
- 언어: 한국어, 영어
- 홈페이지 URL: https://plop.sungdong.app
- 지원 URL: https://plop.sungdong.app/support
- 성인용 콘텐츠: 아니요
- 아이콘: `windows/core/src/chrome/extension/icon-128.png`
- 스크린샷과 홍보 그림: `shots.mjs` 가 만든다(한국어, 영어 따로. 홍보 그림은 한 벌)

### 자세한 설명, 한국어

```
보고 있는 웹페이지의 일을 내 컴퓨터의 plop 에 맡기는 확장이에요.

plop 은 Claude, Codex, Gemini 처럼 이미 쓰고 있는 AI 에게 일을 나눠 맡기는 무료 앱이에요. 이 확장은 그 plop 을 내 Chrome 과 이어 줘요. 혼자서는 움직이지 않으니 plop 앱을 먼저 설치해 주세요: https://plop.sungdong.app

할 수 있는 일
• 보던 페이지 맡기기: 위쪽의 plop 단추를 누르고 "이 글을 표로 정리해 줘"처럼 한 줄을 보내요.
• 페이지 지켜보기: "신청 열리면 알려 줘"라고 하면 plop 이 대신 보다가 알려 드려요.
• Chrome 에서 할 일 맡기기: plop 이 새 탭을 열어 찾고, 고르고, 적어요. plop 이 연 탭은 "plop" 묶음에 모여요.

지키는 것
• 결제, 주문, 제출 단추는 plop 이 누르지 않고 그 앞에서 멈춰요. 단추 이름만으로 알기 어려운 곳도 있으니 중요한 일은 직접 확인해 주세요.
• 비밀번호 칸, 카드 번호 칸, 파일 칸은 다루지 않아요.
• 내가 열어 둔 탭은 plop 단추로 맡겼을 때만 읽어요.

정보가 가는 곳
맡기거나 지켜보게 한 페이지의 주소와 글은 내 컴퓨터의 plop 으로 가고, plop 이 그것을 내가 고른 AI 서비스에 내 계정으로 보내요. 로그인해야 보이는 페이지도 같아요. 확장을 만든 사람에게는 오지 않아요. 처음 연결할 때 확장이 이 내용을 보여 드리고 동의를 받아요.
개인정보처리방침: https://plop.sungdong.app/privacy#chrome

필요한 것
• plop 이 설치된 Mac
• Claude, Codex, Gemini 가운데 하나

코드는 모두 공개되어 있어요: https://github.com/tjdejdsla-star/plop
```

### 자세한 설명, 영어

```
Hand work on web pages to plop on your own computer.

plop is a free app that splits work between the AI tools you already use, such as Claude, Codex and Gemini. This extension links it to your Chrome. It does nothing on its own, so install the plop app first: https://plop.sungdong.app

What it does
• Hand over the page you're on: press the plop button and send a line, like "turn this into a table".
• Watch a page: say "let me know when sign-up opens" and plop keeps checking, then lets you know.
• Do a job in Chrome: plop opens its own tabs to look things up, pick and fill in. They stay together in a tab group named "plop".

What it won't do
• plop doesn't press pay, order or submit buttons. It stops there. Some buttons are hard to tell by name, so check important things yourself.
• It doesn't touch password, card number or file fields.
• It reads a tab you opened only when you hand it over with the plop button.

Where your information goes
The address and text of a page you hand over or ask plop to watch go to plop on your computer, and plop sends them to the AI service you chose, under your own account. This includes pages you can only see when signed in. Nothing comes to the maker of this extension. The extension shows you this and asks for your consent before it connects for the first time.
Privacy policy: https://plop.sungdong.app/privacy#chrome

What you need
• A Mac with plop installed
• At least one of Claude, Codex or Gemini

All of the code is public: https://github.com/tjdejdsla-star/plop
```

## 개인 정보 보호

심사하는 사람이 읽는 칸이라 영어로 적는다.

- 단일 목적 (Single purpose)

  > Lets the user hand web page tasks to plop, an app running on the same computer: the page they are viewing, a page they want watched, or a job plop carries out in tabs it opens.

- 권한이 필요한 까닭

  | 권한 | 적을 글 |
  |---|---|
  | `scripting` | Reads the text of the page the user hands over, and reads, clicks and fills the pages in tabs opened by plop for the user's job. The injected function is page.js, which ships in the package. |
  | `tabGroups` | Keeps the tabs plop opened in one group named "plop", so the user can always tell them apart from their own. |
  | `storage` | Keeps the key that links the extension to plop on this computer, and the IDs of the tabs plop opened so that it never acts on any other tab. No page content is stored. |
  | `alarms` | Reconnects to plop on this computer when plop or Chrome has been restarted. |
  | `nativeMessaging` | Used when the user connects the extension to the plop app installed on this computer (host name app.plop.chrome), so that the two can confirm each other's identity. No page content goes through it. |
  | `webNavigation` | When a page in a tab opened by plop opens another tab, marks that new tab as part of the same job (onCreatedNavigationTarget). No browsing history is recorded. |
  | 호스트 권한 `http://*/*`, `https://*/*` | The user decides which site a job is about, so it can be any site. The extension runs on a page only when the user hands that page over with the plop button, asks for it to be watched, or gives plop a job that opens it. It has no content scripts that run on their own. activeTab is not enough because watching and jobs happen in tabs the extension opens in the background, without a click. |

- 원격 코드: 사용하지 않음

  > (까닭을 적는 칸이 나오면) All code ships in the package. Messages from plop are data that select one of a fixed list of actions (open, go, read, text, click, fill, enter, scroll, list, close, release) defined in worker.js. Nothing received is evaluated as code.

- 모으는 정보: 아래 넷에 표시
  - 개인 식별 정보: 맡긴 페이지에 적혀 있거나, 일에 필요해 칸에 적는 이름과 주소
  - 개인 커뮤니케이션: 사용자가 메일이나 대화 페이지를 맡길 때
  - 웹 기록: 맡기거나 지켜보는 페이지의 주소와 제목
  - 웹사이트 콘텐츠: 그 페이지의 글
- 확인 세 줄(팔거나 넘기지 않음, 목적 밖에 쓰지 않음, 신용 평가에 쓰지 않음): 모두 표시
- 개인정보처리방침 URL: https://plop.sungdong.app/privacy

## 배포

- 결제: 무료
- 공개 상태: 공개
- 지역: 모든 지역

## 시험 방법 (Test instructions)

```
The extension works with plop, a free and open-source Mac app. No account or password is needed.

1. On a Mac, install plop from https://plop.sungdong.app and finish its setup window. Sign in to one AI tool when asked (Claude, Codex or Gemini). You can skip this: linking and the button still work without it. If the setup window shows a "Connect Chrome" step, press "Later".
2. Open plop, then install the extension. A page opens and says what is sent and where. Press "Agree and connect".
3. In plop, open Settings > Mac > Chrome and press Connect. Do step 2 first: plop then finds the extension by itself and does not ask for a Mac password.
4. Open any article, press the plop button in the toolbar, type "Summarize this page" and press Enter. The job appears in plop.
5. To see it work in its own tabs, type in plop: "In Chrome, open example.com and tell me what it says." The tab opens in a group named "plop".

Source code: https://github.com/tjdejdsla-star/plop (windows/core/src/chrome). noise.js is a minified build of the open-source @noble/curves, @noble/ciphers and @noble/hashes libraries plus link/web/src/noise.js from the same repository. It encrypts the connection to plop on this computer.
```

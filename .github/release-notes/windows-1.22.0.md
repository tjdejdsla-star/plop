## plop 1.22.0 (Windows)

**달라진 점**
- 다른 컴퓨터의 plop 을 볼 때 그 이름과 "이 PC 로 돌아가기"가 제목 막대 안으로 들어가, 화면을 한 줄 더 넓게 써요. Mac 과 잇는 안내도 네 걸음으로 다시 썼어요.
- 켤 때 나오는 물방울이 홈의 물방울과 똑같고, 그 자리에서 끊기지 않고 이어져요. 물방울 소리도 새로 만들었어요.
- 화면을 한 벌로 맞추고 정돈했어요. 없어도 알 수 있는 연한 설명 글을 지우고, 보여 줄 것이 없는 빈 칸은 저절로 열리지 않아요.
- 결과가 내용에 맞는 모양으로 나와요. 사진은 나란히, 견주기는 표, 숫자는 도표로 보여요.
- 결과의 사진을 누르면 창을 가득 채워 보여요. 같은 결과의 사진은 옆으로 넘기고, 고친 화면의 전과 후는 겹쳐 밀어 보거나 나란히 놓고 견줘요.
- 프로젝트 대화창에서 스레드마다 어떻게 되었는지 plop 이 알려 줘요. 스레드가 많으면 10개까지 보이고 나머지는 펼쳐 봐요.
- Super 로 맡긴 일은 하는 동안 묻지 않고, 다 한 뒤 카드 한 장으로 한 번만 여쭤요. 거기서 허락한 것만 해요.
- Super 로 맡긴 일은 로그인해 둔 Chrome 도 직접 다뤄요. Chrome 에 Claude 확장이 있고 Claude Code 가 2.1.295 이상이면 돼요. 결제, 주문, 제출, 보내기, 지우기는 누르지 않고 내가 할 일로 남겨요.
- 터미널에서 직접 켠 Claude Code 와 Codex 의 권한 물음에도 plop 이 정해 둔 권한대로 대신 답해요. 설정 › 권한에서 켜요. 사람이 정할 것은 그 터미널에 그대로 남아요.
- 설정을 자주 쓰는 차례로 다시 묶었어요. AI 가 맨 앞이고, 보관함과 최근 삭제가 바로 보여요.
- 결과 카드에서 다음에 할 일이 맨 아래 단추 둘로 모여요. 하는 중인 일도 끝난 일과 같은 표로 어디까지 했는지 보여요.
- 큰 일은 시작하기 전에 다른 AI 와 계획을 한 번 더 살펴요. AI 가 둘 이상 이어져 있을 때예요.
- 인터넷을 쓰거나 사진을 볼 AI 가 없으면 지어내지 않고, 무엇이 모자라고 어디서 이을지 알려 줘요.
- 넓은 창에서도 되돌린 뒤 옮긴 차례를 누르면 보관한 스레드로 가요.
- 고치게 하기를 빨리 두 번 누르면 같은 일을 두 번 시키던 것, 미리 볼 사진이 없는 화면 결과에서 파일을 열 길이 없던 것, 창을 줄이면 보던 대화 끝을 놓치던 것, 누르는 순간 화면이 새로 그려지면 단추가 안 눌리던 것을 고쳤어요.

**설치**
1. 아래 Assets 에서 `plop-1.22.0-setup.exe` 를 받아 여세요. 1.21.0 을 쓰고 있으면 설정에서 바로 바꿀 수도 있어요.
2. 아직 Microsoft 의 확인을 받은 서명이 없어 파란 창이 떠요. **추가 정보**를 누르고 **실행**을 누르세요. 브라우저가 받기를 막으면 그 파일의 메뉴에서 **유지**를 고르세요.
3. 스마트 앱 컨트롤이 켜진 PC 에서는 윈도우가 설치를 막을 수 있어요.

**아직 확인하지 못한 것**
- 새 윈도우 11 에서 단추와 기능을 하나씩 눌러 봤지만, AI 의 답은 흉내로 했어요. 실제 AI 계정과 Google, GitHub 계정으로는 아직 써 보지 못했어요.
- 로그인해 둔 Chrome 다루기는 진짜 Claude Code 로 누르기 전에 막는 것까지 확인했고, 진짜 확장과 로그인된 사이트로는 아직이에요.
- 한국어 입력기, 실제 iPhone 과의 연결, PC 를 다시 켤 때 저절로 켜지는 것, 관리자가 아닌 계정, 회사나 학교 인터넷에서 집 컴퓨터에 닿는지도 아직이에요.
- 집에 있는 Mac 의 plop 을 이 PC 에서 쓰려면 Mac 쪽에도 새 판이 있어야 해요. 지금 공개된 Mac판 1.18.0 에는 아직 이을 단추가 없어요. PC 끼리는 1.19.0 부터 이을 수 있어요.
- 아이폰 사진(HEIC)과 영상 속 장면은 윈도우에서 AI 가 열어 보지 못해요. 파일은 받아 두고 그렇다고 알려요.
- 문제가 있으면 [Issues](https://github.com/tjdejdsla-star/plop/issues) 에 알려 주세요.

**필요한 것:** Windows 11, 그리고 Claude Code 나 Codex 같은 AI 를 쓸 수 있는 계정 하나

---

## plop 1.22.0 for Windows

**What's new**
- When you're viewing plop on another computer, its name and the way back to this PC now sit in the title bar, so you get a full extra row of space. The guide for connecting to a Mac is rewritten in four steps.
- The droplet you see at startup is now the same one as on Home, and it carries on without a jump. The water sound is new too.
- Screens now share one design and are tidier. Faint explanations you didn't need are gone, and empty panels no longer open by themselves.
- Results take the shape that suits them: photos side by side, comparisons as tables, numbers as charts.
- Pictures in a result now open across the whole window. Step sideways through the rest of that result, and compare before and after by sliding one over the other or side by side.
- In a project's conversation, plop reports how each thread went. Long projects show 10 threads and tuck the rest away.
- A Super job no longer stops to ask along the way. It asks once, on one card, when it's done, and does only what you allow there.
- A Super job can also use the Chrome you're signed in to. This needs the Claude extension in Chrome and Claude Code 2.1.295 or later. It never presses pay, order, submit, send, or delete. Those are left for you.
- plop can answer permission prompts from Claude Code and Codex running in your own terminal, following the permissions you set. Turn it on in Settings > Permissions. Anything you should decide stays in that terminal.
- Settings are regrouped in the order they get used. AI comes first, and the archive and recently deleted items are visible right away.
- On a result card, what to do next sits in two buttons at the bottom. Running jobs show their steps in the same table as finished ones.
- Big jobs have their plan checked by another AI before they start, when two or more are connected.
- If no connected AI can use the internet or see pictures, plop says what is missing and where to connect it instead of guessing.
- In a wide window too, the link to turns moved by a rewind opens the archived thread.
- Fixed: pressing **Have AI fix it** twice quickly sent the same job twice, a web page result without a preview picture had no way to open its file, shrinking the window could lose the end of the conversation, and a button could miss a press if the screen redrew at that moment.

**Install**
1. Download `plop-1.22.0-setup.exe` under Assets and open it. If you already use 1.21.0, you can also update from Settings.
2. The installer isn't code-signed yet, so Windows shows a blue warning. Choose **More info**, then **Run anyway**. If the browser holds the download back, choose **Keep** in that file's menu.
3. On a PC with Smart App Control turned on, Windows may block the installer.

**Not tested yet**
- Every button and feature was pressed on fresh Windows 11 machines, but the AI's answers were a stand-in. It hasn't been used with real AI, Google, or GitHub accounts yet.
- For signed-in Chrome, the check before each press was tested with the real Claude Code, but not yet with the real extension or a signed-in site.
- Also untested: the Korean input method, a real iPhone, starting by itself after a restart, accounts without administrator rights, and reaching your home computer from an office or school network.
- To use plop on your Mac at home from this PC, the Mac needs a newer version too. The current public Mac release, 1.18.0, doesn't have the button yet. Two PCs can connect from 1.19.0 on.
- On Windows the AI can't open iPhone photos (HEIC) or look at scenes inside a video. plop keeps the file and says so.
- If something goes wrong, tell us in [Issues](https://github.com/tjdejdsla-star/plop/issues).

**Requirements:** Windows 11, and an account for an AI tool such as Claude Code or Codex

[Website](https://plop.sungdong.app/)

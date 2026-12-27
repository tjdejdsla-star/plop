# newapp — plop 이 새 아이폰·맥·웹 앱을 이 Mac 에서 끝까지 만드는 도구

## 만드는 순서
1. **정하기(코드 전에 세 줄).** 누가 언제 켜는지 · 켜자마자 첫 화면에서 무엇이 보이거나 되는지 · 화면 목록(많아야 셋). 부탁에 없는 기능은 넣지 않는다.
   어느 앱인지는 쓰는 자리로 정한다: 폰에서 혼자 쓰고 기록이 남아야 하면 아이폰, 일하는 동안 곁에 떠 있어야 하면 맥(창 없이 메뉴 막대면 `--menubar`), 사진 한 장 넣고 결과만 보거나 여러 기기·남과 같이 쓰면 웹. 사용자가 말했으면 그대로.
2. **틀.** `create` (아이폰은 그대로, `--mac` · `--menubar` · `--web`).
3. **셈부터.** 날짜·남은 시간·색 뽑기처럼 틀리면 안 되는 셈은 화면과 떼어 놓고 작은 시험으로 먼저 맞춘다(자정, 기한 당일, 빈 값, 아주 긴 이름).
4. **화면.** 일에 `[만드는 화면의 바탕]` 글이 붙어 있으면 먼저 읽고, 느낌과 색, 여백, 단추는 거기서 정한다. 시스템 글꼴과 시스템 색(밝게·어둡게가 저절로), 강조색 하나, 가장 자주 할 일은 엄지가 닿는 아래쪽에. 처음 켠 빈 화면도 만든다(무엇을 누르면 되는지 한 줄). 지우기·되돌리기가 있으면 실수했을 때 돌아갈 길을 둔다. 이모지 금지.
5. **아이콘.** 하는 일을 한 덩이 모양으로 그린 정사각형 SVG(글자·가는 선 없이, 바탕 꽉 차게) → `icon`.
6. **보고 고치기.** `shot --screens "화면,화면"` → `모아보기.png` 를 Read 로 열어 본다. 글자가 잘리거나 겹침, 어둡게에서 안 보이는 글자, 큰 글씨에서 깨짐, 빈 화면, 단추 줄 어긋남을 찾아 고치고 다시 찍는다. 한 번에 통과했다고 넘기지 말고 적어도 한 번은 고쳐 다시 찍는다.
   **사용자 화면에 띄우지 않는다.** 시험은 `shot` 과 앱 안 시험으로 한다(보이지 않게 돈다). 만든 앱을 `open` 으로 켜거나 사용자의 Safari·Chrome 에 시험 화면을 열지 않는다. 꼭 켜 봐야 했으면 확인한 바로 뒤에 그 번호만 끄고 탭을 닫는다. 앱은 처음 켜질 때 설정 창을 저절로 띄우지 않게 만든다.
7. **끝까지.** 아이폰·맥은 `install`, 모두 `repo`. 웹 앱은 결과에 `보여 줄 것: …/index.html` 을 적으면 폰의 plop 에서도 바로 열려 쓸 수 있다. 남에게도 열리는 주소로 올리는 것(`publish`)은 사용자가 그렇게 말했을 때만 한다(말이 없었으면 못 한 것이 아니라 더 알아둘 것에 한 줄). 올리기 전에 실제 사람 이름·학생 정보·비밀 글이 파일에 없는지 본다. `publish` 는 plop 이 카드로 한 번 물으니 "올리기:" 줄로 따로 묻지 말고 바로 돌리고, 나온 주소를 결과 첫머리에 적는다.

## 명령
    bash tools/newapp/newapp.sh create <slug> "보이는 이름" [--mac | --menubar | --web] [--caps homekit,push,camera,photos,location,mic,healthkit,icloud]
    bash tools/newapp/newapp.sh icon    <폴더> <그림.svg>
    bash tools/newapp/newapp.sh shot    <폴더> [<drafts>/플롭-번호] [--screens "목록,적기"]   # 밝게·어둡게·큰 글씨(아이폰)·넓은 화면(웹) → build/shots/모아보기.png (+ plop 결과 '후' 사진)
    bash tools/newapp/newapp.sh clip    <폴더> <drafts>/플롭-번호 ["걸음"]  # 아이폰 앱이 켜지는 모습부터 짧은 영상
    bash tools/newapp/newapp.sh build   <폴더>   # Release 빌드, 자동 서명(아이폰은 새 App ID·기능도 알아서 등록)
    bash tools/newapp/newapp.sh install <폴더>   # 아이폰 앱은 보이는 아이폰에, 맥 앱은 응용 프로그램 폴더에 넣음(메뉴 막대 앱만 뒤에서 켬)
    bash tools/newapp/newapp.sh repo    <폴더>   # GitHub 비공개 저장소
    bash tools/newapp/newapp.sh publish <폴더>   # 웹 앱을 남도 여는 https 주소로. 고친 뒤 다시 하면 같은 주소가 새 판으로 바뀜. 내리기는 unpublish
    bash tools/newapp/newapp.sh testflight <폴더> # 아이폰 앱만, App Store Connect 에 앱이 있을 때만

## 화면 찍기 약속
- 아이폰: 틀의 `Shots.demo` 가 참이면 예시 자료를 쓰고(저장된 자료는 안 건드림), `Shots.screen` 이 "적기" 이면 그 화면을 바로 연다. `--screens` 에 적는 이름과 같게.
- 맥: 틀의 `Shots.screens` 에 화면마다 한 줄씩 더한다. 앱이 스스로 그려 저장하므로 화면 녹화 권한이 없어도, 메뉴 막대 앱이어도 된다.
- 웹: 주소 끝 `#demo&screen=적기`. 틀의 `demo` · `screen0` 을 쓴다.
- 예시 자료에 실제 사람 이름을 쓰지 않는다.

## 알아둘 것
- xcodegen·brew 없이 Xcode 만 있으면 된다. 프로젝트는 '폴더 그대로 묶기'라서 <폴더>/<타깃>/ 에 .swift 를 넣기만 하면 빌드에 들어간다.
- 웹 앱은 index.html 한 파일에 다 담는다(바깥 스크립트·서버 없음). plop 결과 창은 저장을 막으니 틀의 `keep` 으로 저장하면 거기서도 멈추지 않는다.
- 설정: plop data/newapp.env (APPS_DIR, BUNDLE_PREFIX, TEAM, 웹 앱을 올릴 폴더 WEB_DIR 와 그 폴더가 열리는 주소 WEB_URL). 비어 있으면 Xcode 계정과 GitHub 계정에서 찾는다. `NEWAPP_DRY=1` 이면 기기에 넣기·저장소 만들기·주소로 올리기를 흉내만 낸다.
- 화면 찍기는 plop 화면 찍기(tools/appshot.mjs)와 같은 길을 쓴다(capture-1210). 가상 아이폰은 새로 만들지 않고 newapp-shot 이나 꺼진 아이폰 하나를 켜 쓰고, 내가 켠 것만 끈다.
- 2026-12-03 아이폰 길 시험, 2026-12-17 맥·웹 길과 아이콘·모아 보기 시험(tests/newapp_1217_test.py).

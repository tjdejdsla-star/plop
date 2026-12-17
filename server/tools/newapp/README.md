# newapp — plop 이 새 아이폰 앱을 이 Mac 에서 끝까지 만드는 도구

    bash tools/newapp/newapp.sh create <slug> "보이는 이름" [--caps homekit,push,camera,photos,location,mic,healthkit,icloud]
    bash tools/newapp/newapp.sh build   <폴더>   # 실기기 Release 빌드, 자동 서명(새 App ID·기능도 알아서 등록)
    bash tools/newapp/newapp.sh shot    <폴더> [<drafts>/플롭-번호]   # 시뮬레이터 화면 찍기 → <폴더>/build/shots/ (+ plop 결과 '후' 사진)
    bash tools/newapp/newapp.sh clip    <폴더> <drafts>/플롭-번호 ["걸음"]  # 켜지는 모습부터 짧은 영상 → plop 결과에 붙음
    bash tools/newapp/newapp.sh install <폴더>   # 보이는 아이폰에 넣고 켬
    bash tools/newapp/newapp.sh repo    <폴더>   # GitHub 비공개 저장소
    bash tools/newapp/newapp.sh testflight <폴더> # App Store Connect 에 앱이 있을 때만

- xcodegen·brew 없이 Xcode 만 있으면 된다. 프로젝트는 '폴더 그대로 묶기'라서 <폴더>/<타깃>/ 에 .swift 를 넣기만 하면 빌드에 들어간다.
- 설정: plop data/newapp.env (APPS_DIR, BUNDLE_PREFIX, TEAM). 비어 있으면 Xcode 계정과 GitHub 계정에서 찾는다.
- 2026-12-03 집 Mac 에서 시험: create → build(새 App ID app.example.probe + 홈킷 권한 서명) → shot 통과.

- 화면 찍기는 plop 화면 찍기(tools/appshot.mjs) 하나로 한다(2026-12-10 capture-1210). 가상 아이폰은 새로 만들지 않고 newapp-shot 이나 꺼진 아이폰 하나를 켜 쓰고, 내가 켠 것만 끈다.

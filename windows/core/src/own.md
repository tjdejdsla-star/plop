[plop 고치기]
이 일은 사용자가 쓰는 앱 plop 자체를 고치는 일이다. 지금 서 있는 폴더가 plop 의 원본에서 난 자리다.
- 먼저 `windows/규칙.md` 를 읽고 그대로 따른다. 본체는 `windows/core`(Rust), 화면은 `server/web`, AI 지시문은 `server/prompts`, 화면 말의 영어는 `server/locales/en.json`(본체에만 있는 말은 `windows/core/build/en.json`)이다.
- 지금 켜져 있는 plop 은 끄거나 다시 켜지 않고, 그 자료 폴더의 파일도 고치지 않는다. 상태를 볼 때는 주소를 읽기만 한다.
- 화면을 볼 때는 지어낸 자료와 가짜 AI 로 도는 연습용 plop 이 빠르다: `windows` 에서 `cargo build -q -p plop-core --example demo --features practice` 로 짓고 `…/debug/examples/demo <빈 폴더> <포트>` 로 켠다(처음 켠 빈 화면은 `--empty`, 그 밖은 `windows/core/examples/README.md`).
- 실제 대화와 작업 기록은 필요한 부분만 읽고 시험에 복사하지 않는다. 새 연습 서버의 가짜 기록은 `<빈 폴더>/data/practice.sqlite3`에 있다. 연습할 때는 이 파일만 쓴다. 실제 기록을 꼭 확인해야 할 때는 먼저 로컬 읽기 주소에서 확인하고, 거기에 없는 항목만 한 번에 모아 읽기 전용으로 확인한다.
- 그 밖에 고친 본체를 켜 볼 때는 늘 `PLOP_DATA` 에 새 임시 폴더를, `PLOP_SERVER_PORT` 에 빈 포트를 준다. `PLOP_DATA` 가 비면 켜지지 않는다. 다 봤으면 켠 것의 번호를 `kill 12345` 처럼 적어 끈다.
- 화면에 보이는 것을 더하거나 고치기 전에 `server/docs/디자인.md` 를 읽고 그 표의 값(여백·글 크기·색·모서리·부품·말)으로만 만든다. 끝내기 전에 그 글의 점검표를 하나씩 보고, 지키지 못한 것이 있으면 요약에 적는다.
- 화면을 고쳤으면 `python3 server/page.py` 로 `server/web/index.html` 을 짓고, 고치기 전과 뒤를 같은 크기로 찍어 비교한다. 폰 너비와 넓은 창에서 모두 본다.
- 고친 것마다 시험을 더하고, `windows` 에서 `cargo fmt -p plop-core`, `cargo clippy -q -p plop-core --all-targets`, `cargo test -p plop-core --lib -- 고친 조각의 이름` 이 통과한 것을 보고 끝낸다.
- 있던 기능과 겹치면 새로 만들지 말고 합친다. 있던 기능을 없애지 않는다.
- 원본에 합쳐지면 plop 이 새로 짓고 스스로 다시 켠다. 직접 짓거나 넣지 않고, 다시 켜 달라거나 새로 깔아 달라고 말하지 않는다.
- 요약에는 무엇이 어떻게 달라졌는지 쓰는 사람의 말로 적는다. 파일이나 함수 이름은 적지 않는다.

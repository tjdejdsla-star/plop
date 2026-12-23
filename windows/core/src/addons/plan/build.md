아래 바람을 plop 의 '내 기능'으로 만들어 붙여 줘. 붙이는 법은 {root} 안에 <영문 이름> 폴더를 만들고 addon.json 을 넣는 것이다.

addon.json 꼴(명령은 글 목록으로 적고, 도는 자리는 그 폴더다)
{"name": "화면에 보일 이름", "about": "무엇을 해 주는지 한 문장", "input": "받는 것", "output": "내놓는 것", "on": true,
 "when": {"at": ["08:45"], "days": "1-5"} 또는 {"every": 1800, "hours": "7-18", "days": "1-7"},
 "fetch": {"cmd": ["python", "x.py", "fetch"], "timeout": 300},
 "apply": {"cmd": ["python", "x.py", "apply"], "timeout": 300},
 "ask": ["지금 한 번 돌릴 때 쓸 짧은 말"], "perms": ["files.read" | "files.write" | "run" | "net" | "send" | "github"]}
- fetch(가져오기, 없어도 됨): 표준 출력에 {"items": [{"key": "겹치지 않는 이름", "title": "제목", "text": "자료"}]} 하나. 새 것이 없으면 items 를 비운다. 그러면 AI 를 쓰지 않고 조용히 끝난다.
- 자료마다 AI 가 prompt.md 의 지시를 따라 JSON 하나로 답한다. {"say": "알릴 말"} 이면 그대로 알린다.
- apply(반영, 없어도 됨): 표준 입력으로 {"item", "result"} 를 받아 일하고 표준 출력에 {"ok": true, "say": "알릴 말"} 하나.
- 이 PC 에 파이썬이 없으면 powershell 로 쓴다. 비밀번호나 열쇠는 파일에 적지 않는다.
보내기·넣기처럼 바깥에 닿는 것은 처음 한 번은 사람에게 확인받는 꼴로. 붙인 뒤 지금 한 번 돌려 보고 무엇을 붙였는지 쉬운 말로 알려 줘.

바람(사용자 말): {text}
{changes}plop 이 짠 안: {about} / 이름 {name} / 때 {when} / 받는 것 {input} / 내놓는 것 {output}
만들 것: {task}

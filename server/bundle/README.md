# plop 꾸러미 (bundle-1210)

plop 이 맡긴 AI 일에 붙이는 플러그인·스킬·도구를 한곳에 모은 자리예요. 사용자 개인 Claude 설정(전역 플러그인·스킬)과는 따로 돌아요.

- `bundle.json` 목록 하나가 기준이에요. 무엇을 함께 나눠 주고(ship in), 무엇을 처음 쓸 때 받고(ship get), 어떤 일에 켜는지(rule)가 다 여기 있어요.
- `plugins/<이름>/` 함께 나눠 주는 것. 저마다 원래 라이선스 파일과 출처(.plop-source.json)가 들어 있어요. 목록은 NOTICE.md.
- plop 자기 도구(tools/appshot.mjs, tools/newapp, 키 도우미, 설치)와 내 기능 기본 도구(addons_builtin/)는 자리를 옮기지 않고 목록의 plop-tools 로 가리켜요. 내 기능 도구는 어느 AI 든 일 지시문의 [붙여 둔 도구] 로 받아요.
- 처음 쓸 때 받는 것은 `data/bundle/<이름>/` 에 들어가요. `python3 bundle/pack.py get <이름>` (이 Mac 에 이미 깔린 게 있으면 그것을 복사해요).
- 다시 만들기(plop 을 고치는 사람용): `python3 bundle/pack.py build`. 상태 보기: `python3 bundle/pack.py list`.
- 붙이는 규칙은 kit.py 에 있어요. 끄기 `"job_kit": {"off": true}`, 예전처럼 사용자 플러그인을 쓰기 `"job_kit": {"user_plugins": true}`.

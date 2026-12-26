//! 코드 결과: 작업 폴더에 진짜 git 저장소를 만들고, 합친 것과 겹쳐서 둔 것, 합칠 수 있는 것, PR 로 올린 것을 하나씩 둔다.
use crate::paint;
use crate::world::{Task, World, CLUB, FABLE, OPUS, SHOP, SONNET};
use plop_core::prelude::*;
use plop_core::site::git::git;
use plop_core::site::rec::{self, Rec, Round, Site, State};
use plop_core::store::NewAsk;
use std::path::{Path, PathBuf};
use std::process::Command;

const CSS: &str = include_str!("repo/style.css");
const PAGE: &str = include_str!("repo/index.html");
const APP: &str = include_str!("repo/app.js");
const MENU: &str = include_str!("repo/menu.json");

pub fn fill(w: &World) {
    let shop = repo(w, "bakery-order", None);
    workfolder(w, w.name(SHOP), &shop);
    let letter = repo(w, "reading-letter", Some("https://github.com/demo-bakery/reading-letter.git"));
    workfolder(w, w.name(CLUB), &letter);
    notice(w, &shop);
    save(
        w,
        &shop,
        w.on(3, "18:00"),
        "여는 시간 문구 고치기",
        &[("index.html", PAGE.replace("화요일부터 일요일까지, 오전 9시에 열어요", "화요일 쉬어요. 다른 날은 오전 9시에 열어요").as_bytes())],
    );
    photos(w, &shop);
    total(w, &shop);
    contrast(w, &letter);
    letters(w, &letter);
    font(w, &shop);
    // 아직 올리지 않은 일로 PR 만들기를 눌러 볼 수 있게, 가게 저장소도 GitHub 의 것으로 둔다
    hosted(w, &shop, "https://github.com/demo-bakery/bakery-order.git");
    // 합칠 가지를 고를 수 있게 하나 더
    at(w, &shop, 60.0, &["branch", "-q", "autumn-menu"]);
}

/// 그 폴더에서 git 을 그때의 시각으로 부른다.
fn at(w: &World, dir: &Path, min_ago: f64, args: &[&str]) {
    let when = format!("@{} +0900", (w.now - min_ago * 60.0) as i64);
    let out = Command::new("git").args(args).current_dir(dir).env("GIT_AUTHOR_DATE", &when).env("GIT_COMMITTER_DATE", &when).output();
    let said = out.map(|o| (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned()));
    assert!(said.as_ref().is_ok_and(|s| s.0), "git {args:?}: {said:?}");
}

/// 파일을 고쳐 커밋한다.
fn save(w: &World, dir: &Path, min_ago: f64, title: &str, files: &[(&str, &[u8])]) {
    for (name, data) in files {
        write_file(&dir.join(name), data).expect("보기 저장소에 쓰기");
    }
    at(w, dir, min_ago, &["add", "-A"]);
    at(w, dir, min_ago, &["commit", "-q", "-m", title]);
}

fn repo(w: &World, name: &str, remote: Option<&str>) -> PathBuf {
    let dir = w.work.join(name);
    std::fs::create_dir_all(dir.join("photos")).expect("보기 저장소의 폴더");
    at(w, &dir, 0.0, &["init", "-q", "-b", "main"]);
    let photo = |kind| paint::bread(240, 180, kind).png();
    save(
        w,
        &dir,
        w.on(20, "10:00"),
        "첫 화면",
        &[("index.html", PAGE.as_bytes()), ("style.css", CSS.as_bytes()), ("README.md", format!("# {name}\n\n`npm run dev` 로 띄워 봐요.\n").as_bytes())],
    );
    save(
        w,
        &dir,
        w.on(16, "11:30"),
        "메뉴를 파일로 옮기기",
        &[
            ("menu.json", MENU.as_bytes()),
            ("app.js", APP.as_bytes()),
            ("photos/loaf.png", &photo(0)),
            ("photos/round.png", &photo(1)),
            ("photos/scone.png", &photo(2)),
        ],
    );
    let scripts = json!({"name": name, "private": true, "scripts": {"dev": "python3 -m http.server 4173", "test": "node --test", "list": "node list.js"}});
    save(w, &dir, w.on(9, "15:00"), "명령 적어 두기", &[("package.json", format!("{scripts:#}\n").as_bytes())]);
    if let Some(url) = remote {
        hosted(w, &dir, url);
    }
    dir
}

/// GitHub 의 저장소인 것처럼 잇는다. 올린 것은 이 폴더 안의 빈 저장소로 간다.
fn hosted(w: &World, dir: &Path, url: &str) {
    at(w, dir, 0.0, &["remote", "add", "origin", url]);
    let bare = conf::home().join("remotes").join(url.trim_start_matches("https://github.com/"));
    std::fs::create_dir_all(&bare).expect("받는 저장소");
    at(w, &bare, 0.0, &["init", "-q", "--bare", "-b", "main"]);
    at(w, dir, 0.0, &["push", "-q", "origin", "main"]);
}

/// 프로젝트의 폴더로 기억해 둔다. 이 프로젝트에 새로 맡기는 일도 여기서 한다.
fn workfolder(w: &World, project: &str, dir: &Path) {
    let folder = plop_core::workfolders::row(dir).unwrap_or_default();
    let mut all = w.s().get("folders:choices:v1");
    all[project] = json!({"alias": project, "path": folder["path"], "stamp": folder["stamp"]});
    w.s().set("folders:choices:v1", all);
}

/// 일이 따로 고친 자리: 가지 하나와 그 폴더.
fn site(w: &World, origin: &Path, job: i64, title: &str, min_ago: f64, files: &[(&str, &[u8])]) -> Site {
    let name = origin.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (dir, branch) = (plop_core::site::root().join(job.to_string()).join(&name), format!("plop-{job}"));
    at(w, origin, min_ago, &["worktree", "add", "-q", "-b", &branch, &dir.to_string_lossy(), "HEAD"]);
    let base = git(origin).word(&["rev-parse", "HEAD"]).unwrap_or_default();
    save(w, &dir, min_ago, &format!("plop #{job}: {title}"), files);
    w.at(min_ago);
    let hosted = git(origin).word(&["remote"]).is_some();
    let site = Site {
        kind: "git".into(),
        name,
        origin: origin.into(),
        dir,
        branch,
        base_branch: Some("main".into()),
        base,
        opened: now(),
        title: title.into(),
        hosted,
        ..Site::default()
    };
    w.s().set(&format!("folder:job:{job}"), plop_core::workfolders::row(origin).unwrap_or_default());
    site
}

/// 원본에 합치고 자리를 치운다.
fn merge(w: &World, s: &mut Site, job: i64, min_ago: f64) {
    let g = git(&s.origin);
    let before = g.word(&["rev-parse", "HEAD"]).unwrap_or_default();
    let files = g.names(&["diff", "--name-only", "-z", &format!("{before}...{}", s.branch)]);
    at(w, &s.origin, min_ago, &["merge", "-q", "--no-ff", "-m", &format!("plop #{job} 합치기: {}", s.title), &s.branch]);
    w.at(min_ago);
    s.rounds.push(Round { at: now(), before, merge: g.word(&["rev-parse", "HEAD"]).unwrap_or_default(), files, branch: "main".into(), ..Round::default() });
    (s.state, s.merged_at, s.branch_gone) = (State::Merged, Some(now()), true);
    at(w, &s.origin, min_ago, &["worktree", "remove", "--force", &s.dir.to_string_lossy()]);
    at(w, &s.origin, min_ago, &["branch", "-q", "-D", &s.branch]);
}

fn keep(w: &World, job: i64, site: Site) {
    rec::save(&w.app, &Rec { job, sites: vec![site], ..Default::default() });
}

/// 합친 결과: 바뀐 파일, 고치기 앞뒤 화면, 판단 한 줄. 새로 끝났다.
fn photos(w: &World, origin: &Path) {
    let title = w.t("모바일 메뉴 사진 크기", "Menu photos on phones");
    let t = w.thread(82.0, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago: 82.0,
            text: w.t("폰에서 메뉴 사진이 너무 작아. 화면 폭에 맞춰 크게 보이게 해 줘", "The menu photos are tiny on phones. Make them as wide as the screen"),
            title,
            steps: &[
                w.t("지금 화면 찍어 두기", "Take a picture of it now"),
                w.t("사진 크기 고치기", "Change the photo size"),
                w.t("좁은 화면 셋에서 보기", "Check three narrow screens"),
            ],
            need: "code",
            by: OPUS,
            ..Task::default()
        },
    );
    for (n, (ko, en)) in [("메뉴", "menu"), ("장바구니", "basket")].into_iter().enumerate() {
        for (when, after) in [("전", false), ("후", true)] {
            w.draft(&format!("플롭-{id}-{when}-{}.png", w.t(ko, en)), paint::phone(after, n as u32).png());
        }
    }
    let css = CSS
        .replace("  display: flex;\n  gap: 12px;\n  padding: 12px 0;\n  border-bottom: 1px solid #eadfce;", "  display: grid;\n  grid-template-columns: 1fr auto;\n  gap: 8px 12px;\n  padding: 0 0 16px;\n  margin-bottom: 16px;\n  border-radius: 16px;\n  background: #fff;")
        .replace("  width: 64px;\n  height: 64px;", "  grid-column: 1 / -1;\n  width: 100%;\n  aspect-ratio: 4 / 3;\n  object-fit: cover;\n  border-radius: 16px 16px 0 0;");
    let js = APP.replace("alt=\"\">", "alt=\"${item.name}\" loading=\"lazy\">");
    let mut s =
        site(w, origin, id, title, 70.0, &[("style.css", css.as_bytes()), ("app.js", js.as_bytes()), ("photos/scone.png", &paint::bread(960, 720, 2).png())]);
    merge(w, &mut s, id, 38.0);
    keep(w, id, s);
    w.done(id, 38.0, OPUS, w.t(
        "사진을 화면 폭에 맞추고 비율은 4:3으로 고정했어요. 스콘 사진은 작아서 흐려 보여 큰 것으로 바꿨고, 나머지 두 장은 그대로 써도 또렷해요.\n\n요약: 메뉴 사진이 폰 화면 폭에 꽉 차요.\n바뀐 것: 사진이 손톱만 했어요 → 화면 폭에 맞게 커졌어요\n바뀐 것: 사진이 한꺼번에 내려왔어요 → 보이는 것부터 내려와요\n근거: 폭 320, 390, 430에서 끝까지 내려 봤어요\n파일: 없음\n판단: 득실 | 사진이 커진 만큼 한 화면에 보이는 메뉴는 여섯에서 셋으로 줄어요\n다음: 목록으로도 보기 | 사진 없이 이름만 보는 단추도 넣어 줘",
        "Photos now fill the width at a fixed 4:3. The scone photo was too small and looked blurry, so I replaced it; the other two are sharp enough.\n\n요약: Menu photos fill the width of the phone.\n바뀐 것: Photos the size of a thumbnail → As wide as the screen\n바뀐 것: All photos loaded at once → Only the ones you see\n근거: Scrolled to the end at 320, 390 and 430 wide\n파일: 없음\n판단: 득실 | Larger photos mean three items on a screen instead of six\n다음: List view too | Add a button that shows names without photos",
    ));
}

/// 다른 일이 같은 줄을 먼저 고쳐 합치지 못하고 둔 것.
fn notice(w: &World, origin: &Path) {
    let title = w.t("휴무일 안내 띠", "Closed-day notice");
    let ago = w.on(4, "17:20");
    let t = w.thread(ago, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("맨 위에 이번 달 쉬는 날을 알려 주는 띠를 넣어 줘", "Add a bar at the top with this month's closed days"),
            title,
            steps: &[w.t("띠 넣기", "Add the bar"), w.t("원본에 합치기", "Merge it")],
            need: "code",
            by: SONNET,
            ..Task::default()
        },
    );
    let page = PAGE.replace(
        "    <p class=\"hours\">화요일부터 일요일까지, 오전 9시에 열어요</p>",
        "    <p class=\"hours\">오전 9시에 열어요. 이번 달은 14일, 28일에 쉬어요</p>\n    <p class=\"notice\" role=\"status\">14일, 28일은 쉬어요</p>",
    );
    let css = format!("{CSS}\n.notice {{\n  margin: 12px 0 0;\n  padding: 8px 12px;\n  border-radius: 12px;\n  background: #fff4e3;\n  color: #6b3b1f;\n}}\n");
    let mut s = site(w, origin, id, title, ago - 6.0, &[("index.html", page.as_bytes()), ("style.css", css.as_bytes())]);
    let why = w.t("겹침을 두 번 풀어도 또 겹쳤어요", "It still clashed after two tries");
    s.hold("clash", why, vec!["index.html".into(), "style.css".into()]);
    keep(w, id, s);
    w.done(id, ago - 12.0, SONNET, w.t(
        "쉬는 날은 menu.json 이 아니라 화면에 바로 적었어요. 달이 바뀌면 한 줄만 고치면 돼요.\n\n요약: 쉬는 날을 알리는 띠를 만들었고, 아직 합치지는 않았어요.\n바뀐 것: 쉬는 날을 알 수 없었어요 → 맨 위에 바로 보여요\n근거: 폰과 컴퓨터 화면에서 띠가 잘리지 않는지 봤어요\n파일: 없음",
        "The days are written on the page itself, so next month you change one line.\n\n요약: The closed-day bar is ready but not merged yet.\n바뀐 것: No way to know the closed days → They show at the top\n근거: Checked that the bar is not cut off on phone and desktop\n파일: 없음",
    ));
    w.seen(t, id);
    w.at(ago - 12.5);
    w.s().add_ask(NewAsk {
        kind: "합치기".into(),
        title: if w.ko { format!("'{title}' 원본에 합칠까요?") } else { format!("Merge '{title}'?") },
        what: "index.html".into(),
        from: title.into(),
        job: Some(id),
        blocking: false,
        timeout: Some(7.0 * 86_400.0),
        why: Some(format!("{why}.")),
        more: json!({
            "say": w.t("고친 것을 아직 원본에 합치지 않았어요.", "The change is not merged yet."), "does": ["index.html"],
            "if_yes": w.t("원본에 다시 합쳐 봐요. 나중에 되돌리기로 돌릴 수 있어요.", "Tries to merge again. You can undo it later."),
            "if_no": w.t("고친 것은 따로 난 자리에 그대로 두고, 결과 화면에서 언제든 합치거나 버릴 수 있어요.", "The change stays in its own place. You can merge or drop it from the result."),
            "yes_label": w.t("그래도 합치기", "Merge anyway"), "no_label": w.t("나중에", "Later"), "brief": true, "stay": true,
        }),
        ..NewAsk::default()
    });
}

/// 누르면 바로 합쳐지는 것.
fn total(w: &World, origin: &Path) {
    let title = w.t("장바구니 합계 보이기", "Show the basket total");
    let ago = w.on(1, "11:10");
    let t = w.thread(ago, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("담을 때마다 아래에 합계가 바로 보이게 해 줘", "Show the running total at the bottom as people add things"),
            title,
            steps: &[w.t("합계 셈하기", "Add up the basket"), w.t("아래에 붙이기", "Pin it to the bottom")],
            need: "code",
            by: FABLE,
            ..Task::default()
        },
    );
    let page = std::fs::read_to_string(origin.join("index.html"))
        .unwrap_or_default()
        .replace("  </main>", "    <p id=\"total\" class=\"total\" aria-live=\"polite\">0원</p>\n  </main>");
    let js = std::fs::read_to_string(origin.join("app.js")).unwrap_or_default().replace("  basket.set(id, (basket.get(id) ?? 0) + 1);\n", "  basket.set(id, (basket.get(id) ?? 0) + 1);\n  const sum = [...basket].reduce((all, [key, n]) => all + prices.get(key) * n, 0);\n  document.getElementById('total').textContent = `${sum.toLocaleString()}원`;\n").replace("const basket = new Map();", "const basket = new Map();\nconst prices = new Map();");
    let mut s = site(w, origin, id, title, ago - 8.0, &[("index.html", page.as_bytes()), ("app.js", js.as_bytes())]);
    s.hold("dirty", w.t("원본에서 고치던 파일이 있어서 합치지 않았어요", "You were editing the same files, so it was not merged"), vec!["index.html".into()]);
    keep(w, id, s);
    w.done(id, ago - 14.0, FABLE, w.t(
        "담거나 뺄 때마다 바로 바뀌고, 화면을 읽어 주는 도구도 새 합계를 말해요.\n\n요약: 합계가 화면 아래에 늘 보여요.\n바뀐 것: 결제 화면에서야 합계가 보였어요 → 담는 동안 계속 보여요\n근거: 다섯 가지를 담고 빼며 손으로 더한 값과 견줬어요\n파일: 없음",
        "It changes as you add or remove, and screen readers say the new total.\n\n요약: The total is always visible at the bottom.\n바뀐 것: The total showed only at checkout → It shows all along\n근거: Compared with sums done by hand for five items\n파일: 없음",
    ));
    w.seen(t, id);
}

/// GitHub 에 PR 로 올려 둔 것. 검사도 리뷰도 통과했다.
fn contrast(w: &World, origin: &Path) {
    let title = w.t("큰 글씨에서도 안 잘리게", "No clipped text at large sizes");
    let ago = w.on(2, "13:30");
    let t = w.thread(ago, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t(
                "글씨를 크게 키워도 단추 글이 잘리지 않게 고쳐서 PR 로 올려 줘",
                "Fix the buttons so their text is not cut off at large sizes, and open a PR",
            ),
            title,
            steps: &[w.t("잘리는 곳 찾기", "Find what gets cut"), w.t("크기를 글에 맞추기", "Let the size follow the text"), w.t("PR 올리기", "Open the PR")],
            need: "code",
            by: OPUS,
            ..Task::default()
        },
    );
    let css = CSS
        .replace("  min-height: 44px;", "  min-height: 2.75em;\n  padding: 0.6em 1.2em;\n  white-space: normal;")
        .replace("font: 16px/1.6", "font: 1rem/1.6");
    let mut s = site(w, origin, id, title, ago - 10.0, &[("style.css", css.as_bytes())]);
    at(w, &s.dir, 0.0, &["push", "-q", "origin", &s.branch]);
    let tip = git(origin).word(&["rev-parse", &s.branch]);
    let url = "https://github.com/demo-bakery/reading-letter/pull/12";
    s.pr_last = json!({"number": 12, "state": "open", "checks": "pass", "review": "approved", "reviews": 1, "head": tip, "count": {"pass": 3, "fail": 0, "running": 0, "talk": 3}});
    (s.pr, s.pr_number, s.pr_repo, s.pr_tip) = (Some(url.into()), Some(12), Some("demo-bakery/reading-letter".into()), tip);
    keep(w, id, s);
    w.done(id, ago - 21.0, OPUS, &format!("{}{url}", w.t(
        "크기를 점이 아니라 글자에 맞춰 잡았어요. 글씨를 두 배로 키워도 단추가 함께 커져요.\n\n요약: 큰 글씨에서도 단추 글이 다 보여요. PR 12번이에요.\n바뀐 것: 큰 글씨에서 끝이 잘렸어요 → 단추가 글에 맞춰 커져요\n근거: 글씨 100, 150, 200%에서 눌러 봤어요\n파일: 없음\n더 알아둘 것: ",
        "Sizes now follow the text instead of pixels, so buttons grow with it.\n\n요약: Button text stays whole at large sizes. It is PR 12.\n바뀐 것: Text was cut off at large sizes → Buttons grow with the text\n근거: Pressed every button at 100, 150 and 200%\n파일: 없음\n더 알아둘 것: ",
    )));
    w.seen(t, id);
}

/// GitHub 에 올렸는데 검사가 실패한 것. 줄에 단 댓글도 하나 있다.
fn letters(w: &World, origin: &Path) {
    let title = w.t("지난 편지 모아 보기", "All past letters on one page");
    let ago = w.on(1, "15:40");
    let t = w.thread(ago, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("지난 편지를 달마다 묶어서 한 화면에서 볼 수 있게 하고 PR 로 올려 줘", "Group past letters by month on one page and open a PR"),
            title,
            steps: &[w.t("달마다 묶기", "Group by month"), w.t("PR 올리기", "Open the PR")],
            need: "code",
            by: SONNET,
            ..Task::default()
        },
    );
    let page = PAGE.replace("  </main>", "    <section id=\"letters\">\n      <h2>지난 편지</h2>\n      <ul class=\"months\"></ul>\n    </section>\n  </main>");
    let test = "import test from 'node:test';\nimport assert from 'node:assert';\nimport { letters } from '../app.js';\n\ntest('letters', () => {\n  assert.equal(letters().length, 14);\n});\n";
    let mut s = site(w, origin, id, title, ago - 12.0, &[("index.html", page.as_bytes()), ("tests/letters.test.js", test.as_bytes())]);
    at(w, &s.dir, 0.0, &["push", "-q", "origin", &s.branch]);
    let tip = git(origin).word(&["rev-parse", &s.branch]);
    let url = "https://github.com/demo-bakery/reading-letter/pull/15";
    let count = json!({"pass": 2, "fail": 1, "running": 0, "talk": 1});
    s.pr_last = json!({"number": 15, "state": "open", "checks": "fail", "review": "none", "reviews": 0, "head": "demo15", "count": count, "failed_at": w.now - 40.0 * 60.0});
    (s.pr, s.pr_number, s.pr_repo, s.pr_tip) = (Some(url.into()), Some(15), Some("demo-bakery/reading-letter".into()), tip);
    keep(w, id, s);
    w.done(id, ago - 24.0, SONNET, w.t(
        "편지를 달마다 묶고 새 것부터 보여요.\n\n요약: 지난 편지를 한 화면에서 달마다 봐요. PR 15번이에요.\n바뀐 것: 편지를 하나씩 열어야 했어요 → 달마다 묶여 한눈에 보여요\n근거: 편지 14통이 모두 나오는지 봤어요\n파일: 없음",
        "Letters are grouped by month, newest first.\n\n요약: Past letters are on one page, by month. It is PR 15.\n바뀐 것: You had to open letters one by one → They are grouped by month\n근거: Checked that all 14 letters appear\n파일: 없음",
    ));
    w.seen(t, id);
}

/// 원본에 들어갔다가 되돌린 것. 다시 넣을 수 있다.
fn font(w: &World, origin: &Path) {
    let title = w.t("메뉴 이름 굵게", "Bold item names");
    let ago = w.on(2, "17:05");
    let t = w.thread(ago, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("메뉴 이름이 더 잘 보이게 굵은 글씨로 바꿔 줘", "Make the item names bold so they stand out"),
            title,
            steps: &[w.t("글씨 굵게", "Make them bold")],
            need: "code",
            by: SONNET,
            ..Task::default()
        },
    );
    let css = std::fs::read_to_string(origin.join("style.css")).unwrap_or_default() + "\n.item strong {\n  font-weight: 800;\n}\n";
    let mut s = site(w, origin, id, title, ago - 4.0, &[("style.css", css.as_bytes())]);
    merge(w, &mut s, id, ago - 6.0);
    at(w, origin, ago - 40.0, &["revert", "-m", "1", "--no-edit", "HEAD"]);
    w.at(ago - 40.0);
    if let Some(r) = s.rounds.last_mut() {
        (r.reverted, r.reverted_at) = (git(origin).word(&["rev-parse", "HEAD"]), Some(now()));
    }
    s.state = State::Undone;
    keep(w, id, s);
    w.done(id, ago - 6.0, SONNET, w.t(
        "굵기만 바꾸고 크기는 그대로 두었어요.\n\n요약: 메뉴 이름이 굵게 보여요.\n바뀐 것: 보통 굵기 → 굵은 글씨\n근거: 폰 화면에서 긴 이름도 두 줄을 넘지 않아요\n파일: 없음",
        "Only the weight changed, not the size.\n\n요약: Item names are bold now.\n바뀐 것: Normal weight → Bold\n근거: Long names still fit on two lines on a phone\n파일: 없음",
    ));
    w.seen(t, id);
}

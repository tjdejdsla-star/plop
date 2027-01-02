//! plop 화면에서 보는 항목을 한 번 조회하는 정해진 형식만 구분한다.
use super::command::Desk;
use super::look::keeps_diary;
use super::place::Style;
use super::shell::{Prog, Scan};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

/// 자료 폴더의 실제 기록 파일이어야 한다. 같은 이름의 다른 파일이나 링크는 제외한다.
pub fn only_read(d: &Desk, res: &Scan, text: &str) -> bool {
    if !text.contains("/plop.db") || d.g.style == Style::Windows || !d.close.is_some_and(|c| c.job.is_some() && c.deep == 0) {
        return false;
    }
    let ([p], Some(root)) = (res.progs.as_slice(), d.g.data.first()) else { return false };
    if p.deep || p.handed || res.shifty || res.input || !res.writes.is_empty() || !res.pipes.is_empty() || !res.known.is_empty() || !res.tainted.is_empty() {
        return false;
    }
    let db = format!("{}/plop.db", root.show);
    let Some(args) = text.trim().strip_prefix(&p.head).and_then(gap) else { return false };
    let yes = match p.head.as_str() {
        "sqlite3" | "/usr/bin/sqlite3" => keeps_diary(res) && sqlite(p, args, &db),
        "python3" | "/usr/bin/python3" => python(p, args, &db),
        _ => false,
    };
    yes && !db.contains(['$', '\x60', '\\', '"', '\'', '%', '?', '#', '\n', '\r']) && d.g.spot(None, &db).is_some_and(|s| s.show == db)
}

/// 인자 사이의 공백과 탭만 건너뛴다. 줄바꿈은 다음 명령을 시작할 수 있다.
fn gap(text: &str) -> Option<&str> {
    Some(text.strip_prefix([' ', '\t'])?.trim_start_matches([' ', '\t']))
}

/// 따옴표 안은 공백까지 원문 그대로여야 셸이 값을 끼워 넣을 수 없다.
fn quoted<'a>(text: &'a str, value: &str) -> Option<&'a str> {
    let mark = text.chars().next()?;
    if !matches!(mark, '\'' | '"') {
        return None;
    }
    let (raw, rest) = text.strip_prefix(mark)?.split_once(mark)?;
    (raw == value).then_some(rest)
}

fn sqlite(p: &Prog, text: &str, db: &str) -> bool {
    let [flags @ .., path, q] = p.args.as_slice() else { return false };
    if path != db || !flags.iter().all(|a| a.starts_with('-')) || !select(q) {
        return false;
    }
    let Some(rest) = flags.iter().try_fold(text, |s, flag| gap(s.strip_prefix(flag)?)) else { return false };
    quoted(rest, db).and_then(gap).and_then(|s| quoted(s, q)) == Some("")
}

/// 읽기 전용 표시만으로 파이썬 전체를 허용하지 않는다. 연결 한 번과 결과 출력 한 번만 받는다.
fn python(p: &Prog, text: &str, db: &str) -> bool {
    static START: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\A\s*import[ \t]+sqlite3[ \t]*(?:;|\n)\s*([a-zA-Z_]\w*)\s*=\s*sqlite3\s*\.\s*connect\s*\(",
            r#"\s*('file:[^'\n\\]+'|"file:[^"\n\\]+")\s*,\s*uri\s*=\s*True\s*\)[ \t]*(?:;|\n)\s*"#
        ))
        .unwrap()
    });
    static PRINT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"\Aprint\s*\(\s*([a-zA-Z_]\w*)\s*\.\s*execute\s*\(\s*('[^'\n\\]+'|"[^"\n\\]+")"#,
            r"\s*(?:,\s*\(\s*[0-9]+\s*,\s*\))?\s*\)\s*\.\s*fetch(?:one|all)\s*\(\s*\)\s*\)\s*\z"
        ))
        .unwrap()
    });
    let Some(body) = script(p, text) else { return false };
    let Some(start) = START.captures(body) else { return false };
    let Some(end) = PRINT.captures(&body[start[0].len()..]) else { return false };
    let uri = &start[2];
    let sql = &end[2];
    start[1] == end[1] && uri[1..uri.len() - 1] == format!("file:{db}?mode=ro") && select(&sql[1..sql.len() - 1])
}

fn script<'a>(p: &'a Prog, text: &'a str) -> Option<&'a str> {
    let (args, rest) = match p.args.as_slice() {
        [first, rest @ ..] if first == "-I" => (rest, gap(text.strip_prefix("-I")?)?),
        args => (args, text),
    };
    if let [flag, code] = args {
        return (flag == "-c" && quoted(gap(rest.strip_prefix("-c")?)?, code) == Some("")).then_some(code);
    }
    let (head, "", body) = super::flow::quoted_doc(rest)? else { return None };
    (args == ["-"] && head == "-" || args.is_empty() && head.is_empty()).then_some(body)
}

/// 판정할 때만 단일 값이나 완결된 조건을 감싼 괄호를 공백으로 바꾼다.
/// id=(1 AND ...)처럼 괄호를 풀면 비교 대상이 달라지는 식은 제외한다.
fn ungroup(q: &str) -> Option<Cow<'_, str>> {
    if !q.contains(['(', ')']) {
        return Some(Cow::Borrowed(q));
    }
    static GROUP: LazyLock<Regex> = LazyLock::new(|| {
        let value = r"(?:[0-9]+|\?|'[\w %\-]*')";
        let test = format!(r"[a-z_]+(?:\s*(?:==?|like)\s*{value}|\s+is\s+null)");
        // 표와 열 이름, 함수 인자, 건수는 괄호를 정리한 뒤 원래의 전체 조회 규칙으로 검사한다.
        Regex::new(&format!(r"(?i)\A(?:{value}|[a-z_]+(?:\s*\.\s*id)?|{test}(?:\s+and\s+{test})*|(?:count|substr)\s*\([^()]*\))\z")).unwrap()
    });
    let mut out = String::with_capacity(q.len());
    let mut stack = Vec::new();
    let mut quoted = false;
    for (i, ch) in q.char_indices() {
        if ch == '\'' {
            quoted = !quoted;
        }
        match ch {
            '(' if !quoted => {
                let before = q[..i].trim_end().rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next()?;
                let call = match before.to_ascii_lowercase().as_str() {
                    "count" | "substr" | "table_info" => true,
                    "" | "select" | "where" | "and" | "limit" | "offset" | "by" | "all" | "distinct" | "is" | "like" => false,
                    _ => return None,
                };
                // 겹마다 안쪽을 확인하므로 과도하게 중첩된 입력은 자동 허용에서 뺀다.
                if stack.len() >= 32 {
                    return None;
                }
                out.push(if call { '(' } else { ' ' });
                stack.push((out.len(), call));
            }
            ')' if !quoted => {
                let (start, call) = stack.pop()?;
                if !call && !GROUP.is_match(out[start..].trim()) {
                    return None;
                }
                out.push(if call { ')' } else { ' ' });
            }
            _ => out.push(ch),
        }
    }
    (stack.is_empty() && !quoted).then_some(Cow::Owned(out))
}

fn count_pattern(with_id: bool) -> String {
    // 정수 상수는 모든 행에 값이 있다. 중복을 빼도 같은 건수가 되는 것은 고유 번호뿐이다.
    let id = if with_id { r"|(?:(?:all|distinct)\s+)?(?:(?P<source>jobs|asks|threads)\s*\.\s*)?(?P<pk>id)" } else { "" };
    format!(r"count\s*\(\s*(?:\*|(?:all\s+)?[0-9]+{id})\s*\)(?:\s+(?:as\s+)?[a-z_][a-z0-9_]*)?")
}

// 첫 화면의 최대 100건만 받는다. 쉼표 앞의 숫자는 건수가 아니라 건너뛸 행 수다.
const LIMIT: &str = r"\s+limit\s+(?:(?:[0-9]{1,2}|100)(?:\s+offset\s+0)?|0\s*,\s*(?:[0-9]{1,2}|100))";

/// 표 구조를 보는 기존 조회에도 행 수와 건수 제한은 같은 기준을 적용한다.
pub(super) fn schema_only(q: &str) -> bool {
    static NAMES: LazyLock<Regex> = LazyLock::new(|| {
        let fields = r"(?:name|sql|type|tbl_name)(?:\s*,\s*(?:name|sql|type|tbl_name))*";
        let filter = r"(?:name|type|tbl_name)\s*(?:==?|like)\s*'[\w%]*'";
        let order = r"(?:\s+order\s+by\s+(?:name|type|tbl_name)(?:\s+(?:asc|desc))?)?";
        let shell = r"\.(?:tables|schema|indexes)(?:[ \t]+\w+)?";
        let pragma = r"pragma\s+table_info\s*\(\s*(?:'\w+'|\w+)\s*\)";
        let count = count_pattern(false);
        let select = format!(r"select\s+(?:{count}|\*|{fields})\s+from\s+sqlite_(?:master|schema)");
        Regex::new(&format!(r"(?i)\A\s*(?:{shell}|{pragma}|{select}(?:\s+where\s+{filter}(?:\s+and\s+{filter})*)?{order}(?:{LIMIT})?)\s*;?\s*\z")).unwrap()
    });
    ungroup(q).is_some_and(|q| NAMES.is_match(&q))
}

/// 다른 표, 하위 질의, 임의 함수, 본문 전체 조회는 허용하지 않는다.
fn select(q: &str) -> bool {
    static JOB: LazyLock<Regex> = LazyLock::new(|| {
        let field = r"(?:id|title|status|created|started|finished|summary|result_text|substr\s*\(\s*result_text\s*,\s*[0-9]+\s*,\s*[0-9]+\s*\))";
        // 결과와 요약은 건수를 제한해도 반드시 작업 번호 하나로 좁혀야 한다.
        let job = r"jobs\s+where\s+id\s*==?\s*(?:[0-9]+|'[0-9]+'|\?)";
        let order = r"(?:\s+order\s+by\s+(?:id|created)(?:\s+(?:asc|desc))?)?";
        Regex::new(&format!(r"(?i)\A\s*select\s+{field}(?:\s*,\s*{field})*\s+from\s+{job}{order}(?:{LIMIT})?\s*;?\s*\z")).unwrap()
    });
    static LIST: LazyLock<Regex> = LazyLock::new(|| {
        let fields = r"[a-z_]+(?:\s*,\s*[a-z_]+)*";
        let tables = r"jobs|asks|threads|thread_items";
        let count = count_pattern(true);
        // AND 앞뒤의 조건 순서가 달라도 같은 범위다.
        let filter = |name: &str| format!(r"(?:archived_at\s+is\s+null|(?P<{name}>id|job_id|thread|ref|kind|status|project)\s*==?\s*(?:[0-9]+|'[\w -]+'|\?))");
        let filters = format!(r"(?:\s+where\s+{}(?:\s+and\s+{})?)?", filter("first"), filter("second"));
        let order = r"(?:\s+order\s+by\s+(?:id|created|updated|at)(?:\s+(?:asc|desc))?)?";
        Regex::new(&format!(
            r"(?i)\A\s*select\s+(?:(?P<fields>{fields})|(?P<count>{count}))\s+from\s+(?P<table>{tables}){filters}{order}(?P<limit>{LIMIT})?\s*;?\s*\z"
        ))
        .unwrap()
    });
    let Some(q) = ungroup(q) else { return false };
    if JOB.is_match(&q) {
        return true;
    }
    let Some(c) = LIST.captures(&q) else { return false };
    let table = c["table"].to_ascii_lowercase();
    if c.name("count").is_some() {
        // 이 세 표의 id는 비거나 중복되지 않는다. 대화 안의 항목은 종류와 번호가 합쳐져야 한 건이다.
        let has_id = matches!(table.as_str(), "jobs" | "asks" | "threads");
        return c.name("pk").is_none() || has_id && c.name("source").is_none_or(|s| s.as_str().eq_ignore_ascii_case(&table));
    }
    // 한 작업이나 대화에 여러 기록이 붙는다. 기본 키 전체로 한 건이 보장될 때만 건수 제한을 생략한다.
    let has = |key: &str| ["first", "second"].iter().any(|name| c.name(name).is_some_and(|k| k.as_str().eq_ignore_ascii_case(key)));
    let (fields, single) = match table.as_str() {
        "jobs" => ("id title status created started finished", has("id")),
        "asks" => ("id job_id kind status cat created decided", has("id")),
        "threads" => ("id title project state created updated archived_at", has("id")),
        "thread_items" => ("thread ref kind at", has("kind") && has("ref")),
        _ => return false,
    };
    (single || c.name("limit").is_some()) && c["fields"].split(',').all(|f| fields.split_whitespace().any(|k| f.trim().eq_ignore_ascii_case(k)))
}

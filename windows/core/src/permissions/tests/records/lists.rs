//! 작업이나 대화 하나에도 여러 기록이 붙으므로, 한 건이 보장되는 조회와 목록을 구분한다.
use super::{python, sql, NewJob, Verdict, Work};

fn commands(q: &str) -> [String; 3] {
    [sql(q), python(q), python(q).replace("fetchone()", "fetchall()")]
}

#[test]
fn a_job_or_thread_number_does_not_limit_a_list_to_one_page() {
    let b = Work::talk();
    let s = b.plop.store();
    // 시험 중 생기는 허용 카드가 조회용 기록에 섞이지 않게 다른 작업을 쓴다.
    let j = s.add_job(NewJob { title: "여러 기록".into(), ..Default::default() });
    let t = crate::threads::open(s, None, "여러 항목");
    for n in 1..=101 {
        s.try_x("INSERT INTO asks(job_id,status) VALUES(?, 'allowed')", [j]).unwrap();
        s.try_x("INSERT INTO thread_items(kind,ref,thread) VALUES('talk',?,?)", (n, t)).unwrap();
    }
    let mut missed = vec![];
    for query in [
        format!("SELECT id FROM asks WHERE job_id={j}"),
        format!("SELECT id FROM asks WHERE job_id='{j}' AND status='allowed'"),
        format!("SELECT id FROM asks WHERE status='allowed' AND job_id=={j}"),
        format!("SELECT ref FROM thread_items WHERE thread={t}"),
        format!("SELECT ref FROM thread_items WHERE thread={t} AND kind='talk'"),
        format!("SELECT ref FROM thread_items WHERE kind='talk' AND thread='{t}'"),
    ] {
        for (tail, count) in [("", 101), (" LIMIT 101", 101), (" LIMIT 100", 100), (" LIMIT 0,100", 100), (" LIMIT 1", 1)] {
            let q = format!("{query}{tail}");
            assert_eq!(s.try_q(&q, []).unwrap().len(), count);
            for cmd in commands(&q) {
                let verdict = b.run(&cmd, "super");
                if count > 100 {
                    if !matches!(verdict, Verdict::Ask(_)) {
                        missed.push(q.clone());
                    }
                } else {
                    assert_eq!(verdict, Verdict::Allow, "{cmd}");
                }
            }
        }
    }
    assert!(missed.is_empty(), "확인을 거치지 않은 목록 {}건: {missed:?}", missed.len());
}

#[test]
fn a_reference_number_needs_its_kind_to_identify_one_item() {
    let b = Work::talk();
    let s = b.plop.store();
    let t = crate::threads::open(s, None, "같은 번호");
    let j = b.job;
    for kind in ["job", "talk"] {
        s.try_x("INSERT INTO thread_items(kind,ref,thread) VALUES(?,?,?)", (kind, j, t)).unwrap();
    }
    for query in [
        format!("SELECT thread FROM thread_items WHERE ref={j}"),
        format!("SELECT kind FROM thread_items WHERE thread={t} AND ref={j}"),
        format!("SELECT kind FROM thread_items WHERE ref={j} AND thread={t}"),
    ] {
        assert_eq!(s.try_q(&query, []).unwrap().len(), 2);
        for cmd in commands(&query) {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
        }
    }
}

#[test]
fn binding_a_number_keeps_the_same_list_limit() {
    let b = Work::talk();
    for query in ["SELECT id FROM asks WHERE job_id=?", "SELECT ref FROM thread_items WHERE thread=?", "SELECT thread FROM thread_items WHERE ref=?"] {
        for tail in ["", " LIMIT -1", " LIMIT 100 OFFSET 1", " LIMIT 101", " LIMIT 100 OFFSET 0"] {
            let q = format!("{query}{tail}");
            b.plop.store().try_q(&q, [1]).unwrap();
            let cmd = python(&q).replace(").fetchone()", ", (1,)).fetchall()");
            let verdict = b.run(&cmd, "super");
            if tail == " LIMIT 100 OFFSET 0" {
                assert_eq!(verdict, Verdict::Allow, "{q}");
            } else {
                assert!(matches!(verdict, Verdict::Ask(_)), "{q}");
            }
        }
    }
}

#[test]
fn unique_records_and_totals_still_need_no_card() {
    let b = Work::new();
    for q in [
        "SELECT status FROM jobs WHERE id=1",
        "SELECT id FROM asks WHERE status='pending' AND id=1",
        "SELECT id FROM asks WHERE id=1 AND job_id=2",
        "SELECT title FROM threads WHERE id=1 AND archived_at IS NULL",
        "SELECT title FROM threads WHERE archived_at IS NULL AND id=1",
        "SELECT thread FROM thread_items WHERE KIND='job' AND ref=1",
        "SELECT thread FROM thread_items WHERE ref=1 AND kind='job'",
        "SELECT count(1) FROM asks WHERE job_id=1",
        "SELECT count(*) FROM thread_items WHERE thread=1",
    ] {
        assert!(b.plop.store().try_q(q, []).unwrap().len() <= 1);
        for cmd in commands(q) {
            assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{cmd}");
        }
    }
    b.no_cards();
}

#[test]
fn grouped_filters_return_the_same_record_total_or_first_page() {
    let b = Work::new();
    let s = b.plop.store();
    s.try_x("INSERT INTO jobs(id, result_text) VALUES(57, '확인할 결과')", []).unwrap();
    s.try_x("INSERT INTO asks(id, job_id, status) VALUES(79, 57, 'allowed')", []).unwrap();
    s.try_x("INSERT INTO threads(id, project, title) VALUES(83, 'sample', '대화')", []).unwrap();
    s.try_x("INSERT INTO thread_items(kind,ref,thread) VALUES('job',57,83)", []).unwrap();
    let mut missed = vec![];
    for (start, plain, grouped) in [
        ("SELECT result_text FROM jobs WHERE", "id=57", "(id=57)"),
        ("SELECT summary FROM jobs WHERE", "id=57 LIMIT 1", "(((id) = (57))) LIMIT (1)"),
        ("SELECT substr(result_text,1,2) FROM jobs WHERE", "id='57'", "((id = '57'))"),
        ("SELECT status FROM asks WHERE", "id=79", "(id == 79)"),
        ("SELECT title FROM threads WHERE", "id=83", "((id)=(83))"),
        ("SELECT thread FROM thread_items WHERE", "kind='job' AND ref=57", "((kind='job')AND(ref=57))"),
        ("SELECT COUNT(*) FROM asks WHERE", "job_id=57", "(job_id=57)"),
        ("SELECT count(1) FROM thread_items WHERE", "thread=83", "((thread=83))"),
        ("SELECT id FROM asks WHERE", "job_id=57 LIMIT 100", "(job_id=57) LIMIT 100"),
        ("SELECT id FROM asks WHERE", "job_id=57 AND status='allowed' LIMIT 100", "(job_id=57 AND (status='allowed')) LIMIT (100)"),
        (
            "SELECT title FROM threads WHERE",
            "archived_at IS NULL AND project='sample' LIMIT 100",
            "(archived_at IS NULL) AND (project='sample') LIMIT (0),(100)",
        ),
        ("SELECT ref FROM thread_items WHERE", "thread=83 LIMIT 100", "((thread=83)) LIMIT(100) OFFSET(0)"),
    ] {
        let expected = s.try_q(&format!("{start} {plain}"), []).unwrap();
        assert_eq!(expected.len(), 1);
        let q = format!("{start} {grouped}");
        let actual = s.try_q(&q, []).unwrap();
        assert_eq!(actual.len(), 1);
        assert_eq!(actual[0].0, expected[0].0, "{q}");
        for cmd in commands(&q) {
            if b.run(&cmd, "super") != Verdict::Allow {
                missed.push(q.clone());
            }
        }
    }
    assert!(missed.is_empty(), "다시 물은 조회 {}건: {missed:?}", missed.len());
    b.no_cards();
}

#[test]
fn grouped_primary_key_counts_match_the_row_count() {
    let b = Work::new();
    let s = b.plop.store();
    s.try_x("INSERT INTO asks(job_id,status) VALUES(8,'allowed'),(8,'allowed')", []).unwrap();
    crate::threads::open(s, None, "확인할 대화");
    let mut missed = vec![];
    for (table, filter) in [("jobs", ""), ("asks", " WHERE (job_id=8)"), ("threads", " WHERE (archived_at IS NULL)")] {
        let expected = s.n(&format!("SELECT COUNT(*) FROM {table}{filter}"), []);
        assert!(expected > 0);
        for expr in [
            "COUNT(id)",
            "count ( ( ID ) ) AS n",
            "COUNT(DISTINCT id)",
            &format!("COUNT({table}.id) total"),
            "(COUNT(1))",
            "COUNT(ALL (id))",
            "COUNT((0))",
            "COUNT(ALL 1)",
        ] {
            let q = format!("SELECT {expr} FROM {table}{filter}");
            assert_eq!(s.try_q(&q, []).unwrap()[0].0.values().next().unwrap().as_i64(), Some(expected));
            for cmd in commands(&q) {
                if b.run(&cmd, "super") != Verdict::Allow {
                    missed.push(q.clone());
                }
            }
        }
    }
    assert!(missed.is_empty(), "다시 물은 집계 {}건: {missed:?}", missed.len());
    b.no_cards();
}

#[test]
fn grouped_arguments_and_schema_filters_keep_their_scope() {
    let b = Work::new();
    let q = "SELECT result_text FROM jobs WHERE((id)=(?)) LIMIT (1)";
    assert_eq!(b.plop.store().try_q(q, [b.job]).unwrap().len(), 1);
    let bound = python(q).replace(").fetchone()", &format!(", ({},)).fetchone()", b.job));
    let schema = "SELECT count(*) FROM sqlite_schema WHERE (type='table' AND (name='jobs'))";
    assert_eq!(b.plop.store().n(schema, []), 1);
    assert!(matches!(b.run(&bound, "auto"), Verdict::Deny(_)));
    for cmd in [bound, sql(schema)] {
        assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{cmd}");
    }
    b.no_cards();
}

#[test]
fn grouped_expressions_do_not_grant_a_wider_read() {
    let b = Work::talk();
    for q in [
        "SELECT result_text FROM jobs WHERE (id=1 OR id=2)",
        "SELECT result_text FROM jobs WHERE id=(1 AND status='done')",
        "SELECT id FROM asks WHERE id=(1 AND status='pending')",
        "SELECT COUNT(id) FROM asks WHERE job_id=(1 AND status='pending')",
        "SELECT id FROM asks WHERE (job_id=1) AND (status='pending')",
        "SELECT result_text FROM jobs WHERE (id=(SELECT id FROM jobs LIMIT 1))",
        "SELECT result_text FROM jobs WHERE (id=1) UNION SELECT v FROM kv",
        "SELECT result_text FROM jobs WHERE (id=1); SELECT v FROM kv",
        "SELECT summary FROM jobs WHERE (id=1",
        "SELECT summary FROM jobs WHERE id=1)",
        "SELECT id FROM asks WHERE ((job_id=1))",
        "SELECT ref FROM thread_items WHERE (thread=1) LIMIT (101)",
        "SELECT id FROM asks WHERE (status='allowed') LIMIT (100) OFFSET (1)",
        "SELECT id FROM jobs LIMIT (SELECT v FROM kv)",
        "SELECT id FROM jobs LIMIT (1 + 100)",
        "SELECT id FROM jobs LIMIT (-1)",
        "SELECT COUNT(id) FROM thread_items",
        "SELECT COUNT(id) FROM sqlite_schema",
        "SELECT COUNT(id) FROM kv",
        "SELECT COUNT((tool_input)) FROM asks",
        "SELECT COUNT((result_text)) FROM jobs",
        "SELECT COUNT(job_id) FROM asks",
        "SELECT COUNT(threads.id) FROM jobs",
        "SELECT COUNT(readfile('x')) FROM asks",
        "SELECT COUNT(id), raw FROM jobs",
        "SELECT COUNT(id) FROM jobs WHERE (id=1) OR (raw='x')",
        "SELECT COUNT(id) FROM jobs GROUP BY status",
        "SELECT COUNT(id) FROM jobs; UPDATE jobs SET status='done'",
        "SELECT COUNT(id) FROM jobs WHERE (id=1) -- LIMIT 1",
        "SELECT COUNT((id)) FROM jobs WHERE (raw='x')",
        "SELECT COUNT(DISTINCT tool_input) FROM asks",
        "SELECT COUNT(DISTINCT 1) FROM asks",
        "SELECT COUNT(NULL) FROM jobs",
        "SELECT COUNT((id+1)) FROM jobs",
        "SELECT COUNT((id)) FROM jobs WHERE (id=1) UNION SELECT v FROM kv",
    ] {
        for cmd in commands(q) {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
        }
    }
}

#[test]
fn grouping_never_relaxes_the_read_only_command_check() {
    let b = Work::talk();
    let q = "SELECT COUNT(id) FROM asks WHERE (job_id=1)";
    for cmd in [
        sql(q).replace("-readonly ", ""),
        python(q).replace("mode=ro", "mode=rw"),
        format!("{}; cat .env", sql(q)),
        sql(&format!("SELECT status FROM jobs WHERE {}id=1{}", "(".repeat(33), ")".repeat(33))),
    ] {
        assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
    }
    for cmd in commands(q) {
        assert!(matches!(b.run(&cmd, "auto"), Verdict::Deny(_)), "{cmd}");
    }
}

#[test]
fn a_nullable_column_and_a_unique_id_can_have_different_counts() {
    let b = Work::talk();
    let s = b.plop.store();
    s.try_x("INSERT INTO asks(job_id,status) VALUES(1,'allowed'),(NULL,'allowed')", []).unwrap();
    let total = "SELECT COUNT(id) FROM asks WHERE (status='allowed')";
    let linked = "SELECT COUNT(job_id) FROM asks WHERE (status='allowed')";
    assert_eq!(s.n(total, []), 2);
    assert_eq!(s.n(linked, []), 1);
    for cmd in commands(total) {
        assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{cmd}");
    }
    b.no_cards();
    for cmd in commands(linked) {
        assert!(matches!(b.run(&cmd, "super"), Verdict::Ask(_)), "{cmd}");
    }
}

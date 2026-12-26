use super::*;

const PLOP: &str = r"C:\Users\홍 길동\AppData\Local\plop\plop.exe";

fn read(t: &Tool) -> Value {
    parse(&std::fs::read_to_string(t.file()).unwrap())
}

#[test]
fn turning_it_on_and_off_leaves_what_the_person_wrote() {
    let _data = crate::temp::data("terminal-ai");
    for t in &TOOLS {
        let theirs = json!({"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}], "PreToolUse": []}, "z": 1});
        write_file(&t.file(), theirs.to_string().as_bytes()).unwrap();
        put(t, true, Path::new(PLOP)).unwrap();
        let on = read(t);
        assert!(hooked(&on) && on["hooks"]["Stop"].as_array().unwrap().len() == 2, "{on}");
        put(t, true, Path::new(PLOP)).unwrap();
        assert_eq!(read(t), on, "두 번 켜도 하나씩");
        put(t, false, Path::new(PLOP)).unwrap();
        let off = read(t);
        assert_eq!((&off["model"], &off["hooks"]), (&json!("opus"), &json!({"Stop": theirs["hooks"]["Stop"]})));
        let copies = std::fs::read_dir(t.file().parent().unwrap()).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains("bak-plop"));
        assert!(copies.count() > 0, "고치기 전의 것을 남긴다");
    }
}

#[test]
fn the_old_hook_is_replaced_and_a_broken_file_is_left_alone() {
    let _data = crate::temp::data("terminal-ai-old");
    let t = &TOOLS[0];
    let old = json!({"hooks": {"PermissionRequest": [{"matcher": "*", "hooks": [{"type": "command", "command": "/usr/bin/python3 \"/a/tools/ai_hook.py\" --app claude"}]}]}});
    write_file(&t.file(), old.to_string().as_bytes()).unwrap();
    assert!(hooked(&old));
    put(t, true, Path::new(PLOP)).unwrap();
    let asks = read(t)["hooks"]["PermissionRequest"].clone();
    assert_eq!((asks.as_array().unwrap().len(), &asks[0]["hooks"][0]["args"]), (1, &json!(["hook", "claude", "ask"])));
    for broken in ["{\"a\": ", "[]", "{\"hooks\": {\"Stop\": 1}}"] {
        write_file(&t.file(), broken.as_bytes()).unwrap();
        assert!(put(t, true, Path::new(PLOP)).is_err());
        assert_eq!(std::fs::read_to_string(t.file()).unwrap(), broken);
    }
}

#[test]
fn letting_go_makes_no_file_and_clears_ours() {
    let _data = crate::temp::data("terminal-ai-off");
    assert!(let_go().is_empty());
    assert!(!TOOLS[0].file().exists());
    put(&TOOLS[1], true, Path::new(PLOP)).unwrap();
    assert_eq!(let_go(), ["codex"]);
    assert_eq!(read(&TOOLS[1]), json!({}));
}

#[test]
fn a_new_plop_takes_over_only_the_hooks_that_were_on() {
    let _data = crate::temp::data("terminal-ai-renew");
    let old = json!({"hooks": {"PermissionRequest": [{"hooks": [{"type": "command", "command": "'/a/plop' /a/tools/ai_hook.py --app codex"}]}]}});
    write_file(&TOOLS[1].file(), old.to_string().as_bytes()).unwrap();
    renew();
    let now = read(&TOOLS[1]);
    assert!(hooked(&now) && !now.to_string().contains("ai_hook.py"), "{now}");
    assert!(!TOOLS[0].file().exists());
}

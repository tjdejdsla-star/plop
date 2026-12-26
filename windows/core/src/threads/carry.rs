//! 프로젝트 이름이 바뀌면 이름으로 적어 둔 것도 새 이름으로 간다(server/projectname.py 의 carry).
//! 한 프로젝트로 합쳐질 때는 새 이름의 것이 이기고, 권한은 좁은 쪽을 두고, 기억 한 장은 둘을 잇는다.
use super::menu;
use crate::app::A;
use crate::{extend, memory, note, notice, permissions, project};

/// joined: 새 이름의 프로젝트가 전부터 있었나.
pub(super) fn names(app: &A, from: &str, to: &str, joined: bool) {
    let s = &app.store;
    project::rules::renamed(app, from, to);
    menu::project_renamed(s, from, to);
    for table in ["sched", "signals"] {
        s.x(&format!("UPDATE {table} SET project=? WHERE project=?"), (to, from));
    }
    // 하나를 적지 못해도 나머지는 따라가게
    let written = [
        permissions::project_renamed(from, to, joined),
        notice::project_renamed(from, to),
        extend::project_renamed(from, to),
        memory::project_renamed(app, from, to),
    ];
    written.into_iter().filter_map(Result::err).for_each(|why| note!("{why}"));
}

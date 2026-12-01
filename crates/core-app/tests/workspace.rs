use std::path::Path;

use core_app::paths::AppPaths;
use core_app::workspace::{Lang, Workspace, WorkspaceError};
use project::ProjectPackage;

fn ws(root: &Path) -> Workspace {
    let p = AppPaths::under(root);
    p.ensure().unwrap();
    Workspace::new(storage::open_app_db(&p.app_db()).unwrap(), p)
}

#[test]
fn create_lists_as_open_and_recent() {
    let t = tempfile::tempdir().unwrap();
    let mut w = ws(t.path());
    let s = w.create_project("คลิปแรก", None).unwrap();
    assert!(s.dir.starts_with(t.path().join("Projects")));
    assert_eq!(w.open_projects().iter().map(|p| p.id.clone()).collect::<Vec<_>>(), vec![s.id.clone()]);
    let recent = w.recent(10);
    assert_eq!(recent.len(), 1);
    assert_eq!((recent[0].name.as_str(), recent[0].missing), ("คลิปแรก", false));
}

#[test]
fn open_twice_returns_same_project_not_error() {
    let t = tempfile::tempdir().unwrap();
    let mut w = ws(t.path());
    let s = w.create_project("p", None).unwrap();
    let again = w.open_project(&s.dir).unwrap();
    assert_eq!(again.id, s.id);
    assert_eq!(w.open_projects().len(), 1);
}

#[test]
fn locked_by_another_process_is_reported() {
    let t = tempfile::tempdir().unwrap();
    let dir = {
        let p = ProjectPackage::create(t.path(), "busy").unwrap();
        let d = p.dir().to_path_buf();
        p.close().unwrap();
        d
    };
    let holder = ProjectPackage::open(&dir).unwrap();
    let mut w = ws(t.path());
    let err = w.open_project(&dir).unwrap_err();
    assert!(matches!(err, WorkspaceError::LockedElsewhere(_)), "{err:?}");
    assert!(err.message(Lang::Th).contains("เปิดอยู่"), "{}", err.message(Lang::Th));
    assert!(err.message(Lang::En).contains("open in another"), "{}", err.message(Lang::En));
    assert_eq!(err.code(), "locked_elsewhere");
    holder.close().unwrap();
}

#[test]
fn close_releases_lock() {
    let t = tempfile::tempdir().unwrap();
    let mut w = ws(t.path());
    let s = w.create_project("p", None).unwrap();
    w.close_project(&s.id).unwrap();
    assert!(w.open_projects().is_empty());
    ProjectPackage::open(&s.dir).unwrap().close().unwrap();
    assert!(matches!(w.close_project(&s.id), Err(WorkspaceError::NotOpen(_))));
}

#[test]
fn session_restores_after_unclean_exit() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = {
        let mut w = ws(t.path());
        let a = w.create_project("a", None).unwrap();
        let b = w.create_project("b", None).unwrap();
        w.save_session().unwrap();
        (a, b)
        // dropped without closing projects
    };
    let mut w = ws(t.path());
    let restored = w.restore_session();
    assert_eq!(restored.len(), 2);
    assert!(restored.iter().all(|(_, r)| r.is_ok()), "{restored:?}");
    let ids: Vec<String> = w.open_projects().iter().map(|p| p.id.clone()).collect();
    assert_eq!(ids, vec![a.id, b.id]);
}

#[test]
fn moved_project_is_marked_missing_and_restore_continues() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = {
        let mut w = ws(t.path());
        let a = w.create_project("a", None).unwrap();
        let b = w.create_project("b", None).unwrap();
        w.save_session().unwrap();
        w.close_project(&a.id).unwrap();
        w.close_project(&b.id).unwrap();
        (a, b)
    };
    std::fs::rename(&a.dir, t.path().join("moved-away")).unwrap();
    let mut w = ws(t.path());
    let restored = w.restore_session();
    assert!(restored.iter().any(|(d, r)| *d == a.dir && r.is_err()));
    assert_eq!(w.open_projects().iter().map(|p| p.id.clone()).collect::<Vec<_>>(), vec![b.id]);
    let recent = w.recent(10);
    assert!(recent.iter().any(|r| r.dir == a.dir && r.missing), "{recent:?}");
}

#[test]
fn not_a_project_has_a_code_and_messages() {
    let t = tempfile::tempdir().unwrap();
    let mut w = ws(t.path());
    let err = w.open_project(t.path()).unwrap_err();
    assert_eq!(err.code(), "not_a_project");
    assert!(err.message(Lang::Th).contains("ไม่ใช่โปรเจกต์"));
}

#[test]
fn second_copy_of_an_open_project_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let mut w = ws(t.path());
    let s = w.create_project("p", None).unwrap();
    w.close_project(&s.id).unwrap();
    let copy = t.path().join("copy.acsproj");
    copy_dir(&s.dir, &copy);
    w.open_project(&s.dir).unwrap();
    assert!(matches!(w.open_project(&copy), Err(WorkspaceError::AlreadyOpen(_))));
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() { copy_dir(&e.path(), &dest) } else { std::fs::copy(e.path(), dest).unwrap(); }
    }
}

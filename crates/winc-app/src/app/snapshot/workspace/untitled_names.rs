//! 未命名标签的名字在重启前后的测试：备份记下的名字怎样恢复。

use super::session::{back_up_now, backup_root};
use super::*;

/// 重启后未命名标签的名字照原样恢复，同名的也保留；旧版本的备份没有名字，自动编的号避开其他
/// 标签记下的名字。
#[test]
fn untitled_tab_names_survive_a_restart_even_when_they_repeat() {
    let root = backup_root("repeated-untitled");
    let mut app = blank_app(false);
    app.backup.root = Some(root.clone());
    for _ in 0..2 {
        app.new_file();
        app.run(Command::Insert("草稿".into()));
        let id = app.editor.active().unwrap().id;
        app.rename_untitled(id, "笔记");
    }
    back_up_now(&mut app);
    drop(app);
    // 旧版本写的备份：头里没有名字，排在最前面恢复时会自动编为 `new 1`。
    let backups = winc_editor::backup::Backups::new(&root, None);
    let old = r#"winc-backup 1 {"anchor":0,"head":0,"tab":0}"#;
    std::fs::write(backups.dir().join("untitled-old"), format!("{old}\n旧内容")).unwrap();
    let named = r#"winc-backup 1 {"anchor":0,"head":0,"tab":1,"name":"new 1"}"#;
    std::fs::write(
        backups.dir().join("untitled-named"),
        format!("{named}\n内容"),
    )
    .unwrap();

    let mut editor = Editor::default();
    crate::app::restore_at_launch(&mut editor, None, Some(&root));
    let mut names: Vec<String> = (editor.tabs().iter())
        .map(|d| d.name().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["new 1", "new 2", "笔记", "笔记"]);
    let text = |name: &str| {
        let doc = editor.tabs().iter().find(|d| d.name() == name).unwrap();
        doc.text().rope().unwrap().to_string()
    };
    assert_eq!(text("new 1"), "内容");
    assert_eq!(text("new 2"), "旧内容");
}

/// 改过名的空白未命名标签也备份，重启后恢复，再次重启也还在；没改名的空白标签照旧不恢复。
#[test]
fn a_renamed_empty_untitled_tab_survives_restarts() {
    let root = backup_root("named-empty");
    let mut app = blank_app(false);
    app.backup.root = Some(root.clone());
    app.new_file();
    app.new_file();
    let id = app.editor.active().unwrap().id;
    app.rename_untitled(id, "待办");
    back_up_now(&mut app);
    drop(app);

    for _ in 0..2 {
        let mut editor = Editor::default();
        let restored = crate::app::restore_at_launch(&mut editor, None, Some(&root));
        let names: Vec<String> = (editor.tabs().iter())
            .map(|d| d.name().into_owned())
            .collect();
        assert_eq!(names, ["待办"]);
        assert!(!editor.tabs()[0].is_dirty());
        let mut app = App::for_test(editor, Config::default());
        app.backup.root = Some(root.clone());
        app.adopt_restored(restored);
        back_up_now(&mut app);
    }
}

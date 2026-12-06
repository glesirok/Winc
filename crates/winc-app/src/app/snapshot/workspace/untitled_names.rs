//! 未命名标签在重启前后的测试：哪些标签恢复，备份记下的名字怎样恢复。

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

/// 空白的未命名标签也备份，重启后恢复，再次重启也还在，改没改过名都一样。
#[test]
fn empty_untitled_tabs_survive_restarts() {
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
        assert_eq!(names, ["new 1", "待办"]);
        assert!(editor.tabs().iter().all(|doc| !doc.is_dirty()));
        let mut app = App::for_test(editor, Config::default());
        app.backup.root = Some(root.clone());
        app.adopt_restored(restored);
        back_up_now(&mut app);
    }
}

/// 启动时按设置新建、还没用过的空文件不备份：重启后不多出一个标签，按设置重新新建的文件照旧
/// 被打开的第一个文件替换。
#[test]
fn the_unused_startup_file_is_not_backed_up() {
    let root = backup_root("startup-file");
    let mut app = blank_app(false);
    app.backup.root = Some(root.clone());
    app.config.new_file_on_startup = Some(true);
    app.start_with_new_file();
    assert!(app.is_blank());
    back_up_now(&mut app);
    drop(app);

    let mut editor = Editor::default();
    let restored = crate::app::restore_at_launch(&mut editor, None, Some(&root));
    assert_eq!(editor.tab_count(), 0);
    let mut app = App::for_test(editor, Config::default());
    app.backup.root = Some(root.clone());
    app.adopt_restored(restored);
    app.config.new_file_on_startup = Some(true);
    app.start_with_new_file();
    assert_eq!(app.editor.tab_count(), 1);
    assert!(app.is_blank());
    // 用过以后就是普通的未命名标签，照常备份。
    app.run(Command::Insert("x".into()));
    assert!(!app.is_blank());
    back_up_now(&mut app);
    drop(app);
    let mut editor = Editor::default();
    crate::app::restore_at_launch(&mut editor, None, Some(&root));
    assert_eq!(editor.tab_count(), 1);
}

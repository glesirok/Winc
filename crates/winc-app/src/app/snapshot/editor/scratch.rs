//! 临时文件的测试：启动时新建文件、新建文件的默认语言、粘贴时识别语言、最近选择的语言。

use super::*;

/// 当前文档的语言标识。
fn language(app: &App) -> &'static str {
    app.editor.active().unwrap().highlighter.language().id
}

/// 新建一个未命名文件并粘贴 `text`，返回粘贴后的语言。
fn pasted(app: &mut App, text: &str) -> &'static str {
    app.new_file();
    app.set_clipboard(text.to_owned(), false);
    app.paste();
    language(app)
}

#[test]
fn pasting_into_a_blank_untitled_file_detects_the_language() {
    let mut app = blank_app(false);
    assert_eq!(pasted(&mut app, "{\"status\":\"ok\",\"count\":2}"), "json");
    assert_eq!(pasted(&mut app, "<?xml version=\"1.0\"?>\n<a/>\n"), "xml");
    assert_eq!(pasted(&mut app, "<!DOCTYPE html>\n<html></html>"), "html");
    assert_eq!(pasted(&mut app, "#!/bin/sh\necho hi\n"), "shell");
    // 没有把握的内容保持纯文本：以方括号开头和结尾但不是 JSON 的文字。
    assert_eq!(pasted(&mut app, "[1] 见注释 [2]"), "text");
    assert_eq!(pasted(&mut app, "普通的一句话"), "text");

    // 已有内容、已选了语言的文档不识别。
    assert_eq!(pasted(&mut app, "{\"a\":1}"), "json");
    app.set_clipboard("<?xml version=\"1.0\"?>".to_owned(), false);
    app.paste();
    assert_eq!(language(&app), "json");
    app.new_file();
    app.use_language(winc_syntax::detect("a.md"));
    app.set_clipboard("{\"a\":1}".to_owned(), false);
    app.paste();
    assert_eq!(language(&app), "markdown");

    // 关闭设置后不识别。
    app.config.detect_language_on_paste = Some(false);
    assert_eq!(pasted(&mut app, "{\"a\":1}"), "text");
}

#[test]
fn new_files_use_the_default_language() {
    let mut app = blank_app(false);
    app.new_file();
    assert_eq!(language(&app), "text");
    app.config.default_language = Some("markdown".to_owned());
    app.new_file();
    assert_eq!(language(&app), "markdown");
    // 设置的默认语言优先于粘贴时的识别。
    assert_eq!(pasted(&mut app, "{\"a\":1}"), "markdown");
    // 没有这种语言时为纯文本。
    app.config.default_language = Some("no-such-language".to_owned());
    app.new_file();
    assert_eq!(language(&app), "text");
}

#[test]
fn startup_opens_a_new_file_only_when_nothing_is_restored() {
    let mut app = blank_app(false);
    app.start_with_new_file();
    assert_eq!(app.editor.tab_count(), 0);
    app.config.new_file_on_startup = Some(true);
    app.start_with_new_file();
    assert_eq!(app.editor.tab_count(), 1);
    assert!(!app.editor.active().unwrap().is_dirty());
    assert!(app.is_blank());
    // 已有标签或打开了目录时不新建。
    app.start_with_new_file();
    assert_eq!(app.editor.tab_count(), 1);
    let dir = sample_folder("scratch-startup");
    let mut app = app_with(&dir, false);
    app.config.new_file_on_startup = Some(true);
    app.start_with_new_file();
    assert_eq!(app.editor.tab_count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_first_opened_file_or_folder_replaces_the_startup_file() {
    let dir = sample_folder("scratch-replace");
    let started = || {
        let mut app = blank_app(false);
        app.config.new_file_on_startup = Some(true);
        app.start_with_new_file();
        app
    };
    let names = |app: &App| -> Vec<String> {
        let docs = app.editor.documents.iter();
        docs.map(|doc| doc.name().into_owned()).collect()
    };
    let mut app = started();
    app.open_path(&dir.join("a.txt"));
    assert_eq!(names(&app), ["a.txt"]);
    let mut app = started();
    app.open_folder_now(&dir);
    assert!(!names(&app).contains(&"new 1".to_owned()));

    // 修改过的不替换；用户自己新建的文件也不替换。
    let mut app = started();
    app.set_clipboard("x".to_owned(), false);
    app.paste();
    assert!(!app.is_blank());
    app.open_path(&dir.join("a.txt"));
    assert_eq!(names(&app), ["new 1", "a.txt"]);
    let mut app = blank_app(false);
    app.new_file();
    app.open_path(&dir.join("a.txt"));
    assert_eq!(names(&app), ["new 1", "a.txt"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 未命名文件另存时默认的名字带所用语言的扩展名，保存后语言不变；已有名字的沿用。
#[test]
fn saving_an_untitled_file_suggests_the_extension_of_its_language() {
    let dir = sample_folder("scratch-save-name");
    let mut app = blank_app(false);
    app.new_file();
    let id = app.editor.active().unwrap().id;
    assert_eq!(app.save_name(id), "new 1.txt");
    app.use_language(winc_syntax::detect("a.md"));
    assert_eq!(app.save_name(id), "new 1.md");
    app.use_language(winc_syntax::detect("Makefile"));
    assert_eq!(app.save_name(id), "new 1.mk");
    assert_eq!(pasted(&mut app, "{\"a\":1}"), "json");
    let id = app.editor.active().unwrap().id;
    let name = app.save_name(id);
    assert_eq!(name, "new 2.json");
    app.on_picked(Pick::SaveAs(id), Some(dir.join(&name)));
    assert_eq!(language(&app), "json");
    // 已有名字的文件沿用原名，不随所选的语言改。
    app.use_language(winc_syntax::detect("a.md"));
    assert_eq!(app.save_name(id), "new 2.json");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 未命名的标签可以从标签菜单和命令面板改名：输入框预填现在的名字，去掉首尾空白，为空时不改，
/// 含有 `/` 或 `\` 时不改并提示；只改名字不算修改内容。输出标签不能改名。
#[test]
fn untitled_tabs_are_renamed_from_the_tab_menu_and_the_palette() {
    use crate::app::input::context_menu::{MenuCommand, MenuTarget};
    use crate::keymap::Action;
    let dir = sample_folder("scratch-rename");
    let mut app = blank_app(false);
    app.new_file();
    let id = app.editor.active().unwrap().id;
    let offered = |app: &mut App, id| {
        app.open_context_menu(MenuTarget::Tab(id), (0.0, 0.0));
        let found = (menu_commands(app).into_iter()).find(|(c, _)| *c == MenuCommand::RenameTab);
        app.overlays.context_menu = None;
        found.map(|(_, enabled)| enabled)
    };
    assert_eq!(offered(&mut app, id), Some(true));

    app.open_context_menu(MenuTarget::Tab(id), (0.0, 0.0));
    app.run_menu_command(MenuCommand::RenameTab);
    assert_eq!(app.focus, Focus::Prompt);
    assert_eq!(app.bars.prompt_kind, PromptKind::RenameTab { id });
    let field = app.bars.goto_input.as_mut().unwrap();
    assert_eq!(field.selected_text(), "new 1");
    field.set_text("  草稿  ");
    app.submit_prompt();
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.name(), "草稿");
    assert!(!doc.is_dirty());

    let rename = |app: &mut App, input: &str| {
        assert!(app.run_action(Action::RenameTab));
        let field = app.bars.goto_input.as_mut().unwrap();
        assert_eq!(field.selected_text(), "草稿");
        field.set_text(input);
        app.submit_prompt();
    };
    rename(&mut app, "   ");
    assert!(app.notices.is_empty());
    rename(&mut app, "a/b");
    assert_eq!(
        app.notices.take_text().as_deref(),
        Some("标签页名称不能包含「/」或「\\」")
    );
    rename(&mut app, "a\\b");
    assert_eq!(app.editor.active().unwrap().name(), "草稿");
    // 改了名的标签不再占用原来的号。
    app.new_file();
    assert_eq!(app.editor.active().unwrap().name(), "new 1");

    // 输出标签不能改名：菜单里没有这一项，命令面板说明原因。
    let output = app.editor.show_output("输出", "x\n");
    app.editor.active = Some(output);
    let output = app.editor.active().unwrap().id;
    assert_eq!(offered(&mut app, output), None);
    assert!(app.run_action(Action::RenameTab));
    assert!(app.bars.goto_input.is_none());
    assert_eq!(app.status.message.as_deref(), Some("这个标签页不能重命名"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 另存为时默认的文件名用标签上的名字：新建的是 `new N`，改过名的是新名字，都加所用语言的
/// 扩展名。
#[test]
fn saving_an_untitled_tab_suggests_its_name() {
    let mut app = blank_app(false);
    app.new_file();
    app.new_file();
    let id = app.editor.active().unwrap().id;
    assert_eq!(app.save_name(id), "new 2.txt");
    app.rename_untitled(id, "会议记录");
    assert_eq!(app.save_name(id), "会议记录.txt");
    app.use_language(winc_syntax::detect("a.md"));
    assert_eq!(app.save_name(id), "会议记录.md");
}

/// 启动时新建的空白标签改过名以后，不再被第一个打开的文件替换。
#[test]
fn a_renamed_startup_file_is_not_replaced() {
    let dir = sample_folder("scratch-renamed-startup");
    let mut app = blank_app(false);
    app.config.new_file_on_startup = Some(true);
    app.start_with_new_file();
    let id = app.editor.active().unwrap().id;
    app.rename_untitled(id, "待办");
    assert!(!app.is_blank());
    app.open_path(&dir.join("a.txt"));
    let names: Vec<String> = (app.editor.documents.iter())
        .map(|d| d.name().into_owned())
        .collect();
    assert_eq!(names, ["待办", "a.txt"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 有路径的文件也能从标签改名，改的是磁盘上的文件名，没有打开目录时也可以：输入框只选中扩展名
/// 之前的部分；同名的项已存在时不改并提示原因。打开了目录时文件树随之更新。
#[test]
fn saved_files_are_renamed_from_the_tab_with_or_without_a_folder() {
    use crate::app::input::context_menu::{MenuCommand, MenuTarget};
    use crate::keymap::Action;
    let dir = sample_folder("tab-rename-file");
    let mut app = blank_app(false);
    assert!(app.editor.root().is_none());
    let (a, b) = (dir.join("a.txt"), dir.join("b.md"));
    app.open_path(&a);
    let id = app.editor.active().unwrap().id;
    app.open_context_menu(MenuTarget::Tab(id), (0.0, 0.0));
    assert!(menu_commands(&app).contains(&(MenuCommand::RenameTab, true)));
    app.run_menu_command(MenuCommand::RenameTab);
    let field = app.bars.goto_input.as_mut().unwrap();
    assert_eq!((field.text(), field.selected_text()), ("a.txt", "a"));
    field.set_text(" b.md ");
    app.submit_prompt();
    assert!(b.is_file() && !a.exists());
    let doc = app.editor.active().unwrap();
    assert_eq!((doc.id, doc.path.as_deref()), (id, Some(b.as_path())));

    // 同名的项已存在：不改，说明原因。
    assert!(app.run_action(Action::RenameTab));
    app.bars.goto_input.as_mut().unwrap().set_text("short.rs");
    app.submit_prompt();
    assert!(b.is_file());
    assert_eq!(
        app.notices.take_text().as_deref(),
        Some("无法重命名「b.md」：已存在同名项")
    );

    // 打开了目录：文件树换成新的名字。
    let mut app = app_with(&dir, false);
    let c = dir.join("c.md");
    app.open_path(&b);
    assert!(app.run_action(Action::RenameTab));
    app.bars.goto_input.as_mut().unwrap().set_text("c.md");
    app.submit_prompt();
    assert!(c.is_file() && !b.exists());
    let rows = app.editor.workspace.as_ref().unwrap().rows();
    assert!(rows.iter().any(|e| e.name == "c.md"));
    assert!(!rows.iter().any(|e| e.name == "b.md"));
    let _ = std::fs::remove_dir_all(&dir);
}

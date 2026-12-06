//! 从标签改名：未命名标签改标签上显示的名字，有路径的文件改磁盘上的文件名。两者共用顶部的
//! 输入条，打开时填好现在的名字。

use winc_editor::Document;
use winc_i18n::t;

use super::*;

/// 标签能否从标签改名：未命名文档改显示的名字，有路径的文件改文件名；输出、差异、终端等标签
/// 不能改名。
pub(in crate::app) fn renamable(doc: &Document) -> bool {
    doc.is_untitled() || (doc.path.is_some() && doc.title.is_none() && !doc.terminal)
}

impl App {
    /// 打开输入条，给标签 `id` 改名；不能改名的标签（见 [`renamable`]）不处理。
    ///
    /// 未命名标签预填现在的名字并全选；文件预填文件名，同文件树中的重命名一样只选中扩展名之前
    /// 的部分。
    pub(in crate::app) fn open_tab_rename(&mut self, id: DocumentId) {
        let Some(doc) = self.editor.document(id).filter(|doc| renamable(doc)) else {
            return;
        };
        let mut field = TextField::default();
        match doc.path.as_deref() {
            Some(path) => {
                let name = winc_editor::segment_name(path).into_owned();
                field.set_text(&name);
                let stem = name.rfind('.').filter(|&dot| dot > 0);
                field.set_caret(0, false);
                field.set_caret(stem.unwrap_or(name.len()), true);
            }
            None => field.set_text(&doc.name()),
        }
        self.open_prompt(PromptKind::RenameTab { id }, field);
    }

    /// 提交输入条中给标签 `id` 起的名字 `input`：未命名标签见 [`App::rename_untitled`]，文件见
    /// [`App::rename_tab_file`]。
    pub(in crate::app) fn rename_tab(&mut self, id: DocumentId, input: &str) {
        let Some(doc) = self.editor.document(id) else {
            return;
        };
        match doc.path.clone() {
            Some(path) => self.rename_tab_file(&path, input),
            None => self.rename_untitled(id, input),
        }
    }

    /// 把未命名标签 `id` 改名为 `input`（去掉首尾空白）。
    ///
    /// 为空时不改。含有 `/` 或 `\` 时不改并提示：名字是另存为时默认的文件名。只改名字不算修改
    /// 内容；新名字随备份写入（备份的记录比较名字，见 `Written::current`），重启后恢复。
    pub(in crate::app) fn rename_untitled(&mut self, id: DocumentId, input: &str) {
        let name = input.trim();
        if name.is_empty() {
            return;
        }
        if !winc_editor::untitled_name_allowed(name) {
            self.notify(NoticeKind::Error, t!("workspace-rename-tab-invalid"));
            return;
        }
        if let Some(doc) = self.editor.document_mut(id)
            && doc.rename_untitled(name)
        {
            self.request_redraw();
        }
    }

    /// 把文件 `path` 改名为 `input`：留在同一目录下，规则同文件树中的重命名（见
    /// [`winc_editor::rename_at`]），同名的项已存在时不改。为空时不改。
    ///
    /// 不需要打开目录：文件不在打开的目录里时以它所在的目录为界。远端的文件在后台改名（见
    /// [`App::file_work`]）。成功后文件树和已打开的文档换成新路径，失败时提示原因。
    pub(in crate::app) fn rename_tab_file(&mut self, path: &Path, input: &str) {
        let name = input.trim().to_owned();
        if name.is_empty() {
            return;
        }
        // 同文件树中的重命名：先等本机的后台保存完成，否则保存最后的改名会让旧路径上重新出现
        // 该文件。
        if !winc_backend::is_remote(path) {
            self.wait_for_saves();
        }
        let folder = (self.editor.workspace.as_ref()).and_then(|ws| ws.folder_of(path));
        let Some(root) = folder.or_else(|| path.parent()).map(Path::to_path_buf) else {
            return;
        };
        let (from, old) = (path.to_path_buf(), path.to_path_buf());
        let rename = move || winc_editor::rename_at(&root, &from, &name);
        self.file_work(path, rename, move |app, renamed| {
            app.tab_file_renamed(&old, renamed);
        });
    }

    /// 文件 `path` 改名完成：成功时更新文件树（文件在打开的目录里时）和已打开文档的路径，失败时
    /// 提示原因。
    fn tab_file_renamed(&mut self, path: &Path, renamed: std::io::Result<PathBuf>) {
        match renamed {
            Ok(target) => {
                if target != path
                    && let Some(ws) = &mut self.editor.workspace
                    && ws.folder_of(path).is_some()
                {
                    ws.relocated(path, &target);
                }
                self.paths_moved(path, &target);
            }
            Err(e) => {
                let name = winc_editor::display_name(path).into_owned();
                let error = e.to_string();
                let message = t!("workspace-rename-file-failed", name = name, error = error);
                self.notify(NoticeKind::Error, message);
            }
        }
        self.relayout();
        self.request_redraw();
    }
}

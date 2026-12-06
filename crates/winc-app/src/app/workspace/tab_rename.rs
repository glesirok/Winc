//! 给未命名标签改名：打开填好现在名字的输入条，提交时检查并改名。

use winc_i18n::t;

use super::*;

impl App {
    /// 打开输入条，输入未命名标签 `id` 的新名字；输入框预填现在的名字并已全选。
    ///
    /// 不是未命名文档时不处理：有路径的文件在文件树中重命名。
    pub(in crate::app) fn open_untitled_rename(&mut self, id: DocumentId) {
        let Some(doc) = self.editor.document(id).filter(|doc| doc.is_untitled()) else {
            return;
        };
        let mut field = TextField::default();
        field.set_text(&doc.name());
        self.open_prompt(PromptKind::RenameTab { id }, field);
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
}

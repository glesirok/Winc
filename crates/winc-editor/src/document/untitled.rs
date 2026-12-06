//! 未命名文档的改名。

use super::*;

impl Document {
    /// 是否为未命名文档：没有路径，也不是输出、阅读、差异、日志或终端标签。这样的文档可以改名
    /// （[`Document::rename_untitled`]）。
    pub fn is_untitled(&self) -> bool {
        self.path.is_none()
            && self.title.is_none()
            && self.reading.is_none()
            && self.diff.is_none()
            && self.log.is_none()
            && !self.terminal
    }

    /// 把未命名文档改名为 `name`，返回是否改了名。
    ///
    /// 只改标签上显示的名字，不算修改内容，是否有未保存的修改不变。不是未命名文档、名字不能用
    /// （见 [`crate::untitled_name_allowed`]）或与原来的名字相同时不改。
    pub fn rename_untitled(&mut self, name: &str) -> bool {
        if !self.is_untitled()
            || !crate::untitled_name_allowed(name)
            || self.untitled_name.as_deref() == Some(name)
        {
            return false;
        }
        self.untitled_name = Some(name.to_owned());
        self.named = true;
        true
    }

    /// 是否为用户改过名的未命名文档。
    ///
    /// 改名说明这个标签对用户有用：内容为空时也备份、重启后恢复，启动时新建的空白标签改过名后
    /// 也不再被打开的文件替换。
    pub fn is_named(&self) -> bool {
        self.named && self.path.is_none()
    }
}

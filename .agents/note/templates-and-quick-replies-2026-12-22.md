# 设置中的模板与快速回复

- 日期：2026-12-22
- 类型：功能

## 背景

需要保存常用主题和正文，并在写信窗口快速插入；模板由用户在设置中维护。

## 决策

- 模板属于前端偏好，与主题/语言一起存进 `settings.json` 的 `templates` 数组（`MailTemplate`：id、名称、默认主题、正文），不走引擎数据库，备份 config 目录时自然包含。
- 设置对话框新增独立的 Templates 分区，可新增、编辑、删除模板；写信窗口底栏的 Templates 菜单把模板主题填入 Subject（非空时）并把正文插入光标处。
- 正文插入走富文本编辑器的 `insertContentAt` 命令，按普通段落写入，保存时和其他编辑一样生成纯文本与 HTML。

## 方案

- `catmail-frontend/src/settings/templates.rs` 定义 `MailTemplate` 与 `Settings` 的增删改辅助方法及单测；`Settings::default` 带 `templates` / `next_template_id`。
- `catmail-gui/src/windows/settings/templates.rs`：Templates 设置页和编辑弹窗；`windows/settings/mod.rs` 添加导航项。
- `catmail-gui/src/windows/composer/rich.rs` 增加 `Rich::insert_text`；`composer/mod.rs` 增加 Templates 菜单与应用逻辑；表头输入框改为受控 `value`，方便模板回填主题。
- 四种语言目录补齐设置与写信文案；`catmail-gui/src/tests/features.rs` 覆盖设置中新建模板并在写信窗口插入。

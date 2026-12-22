# 列表工具栏的 Empty Trash 按钮

- 日期：2026-12-22
- 类型：功能

## 背景

清理废纸篓原先只在 Trash 文件夹或统一 Trash 的右键菜单里有 "Empty Trash"。用户要求在列表顶部的会话分组切换图标右边增加一个常驻的清理废纸篓图标，默认不可用，只在当前正在查看 Trash 且其中还有邮件时启用。

## 决策

- 按钮放在列表顶部工具栏中：同步按钮、会话分组切换图标、Empty Trash 图标、搜索框（`message_view_button` 之后、`search_field` 之前）。
- 启用条件是当前 [`SelectedPlace`] 解析出的地点至少包含一个 `FolderRole::Trash` 文件夹、当前列表来源正是该地点（搜索等其他来源不算），且 `Listing::messages()` 非空；加载中、空 Trash、其他文件夹和搜索状态下都禁用。
- 禁用状态的图标保持可见并变淡，同时设置 `.disabled(true)`，让鼠标点击和辅助功能都视为不可用。点击后沿用原有确认对话框和永久删除逻辑，不新增删除路径。
- `is_trash_place` 改为同时识别账户 Trash 文件夹与统一/分组 Trash，并从 `folder_commands` 暴露给列表工具栏使用；`empty_trash` 也开放给同 crate 的列表模块。

## 方案

- `crates/catmail-gui/src/mailbox/folder_commands.rs`：`is_trash_place(w, &Place)` 通过 `Place::folders` 和 `FolderRole::Trash` 判断，`empty_trash` 改为 `pub(crate)`。
- `crates/catmail-gui/src/mailbox/list/mod.rs`：新增 `empty_trash_button(w)`，用 `computed` 组合选中地点、侧栏设置、账户列表与 `Listing` 来源/邮件数得到启用状态，显示 `Icon::Trash`，提示和辅助功能名复用 `folder.menu.empty_trash`，测试 id 为 `empty-trash`。
- `crates/catmail-gui/src/tests/folders.rs`：新增 `toolbar_empty_trash_activates_only_in_non_empty_trash`，验证 Inbox 中禁用、选中含邮件的 Trash 后启用、点击确认清空后禁用，再回到 Inbox 仍禁用。
- 同步补充 `docs/architecture/gui.md` 的列表工具栏说明。

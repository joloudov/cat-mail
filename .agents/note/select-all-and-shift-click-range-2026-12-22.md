# Ctrl+A 全选邮件与 Shift+Click 范围勾选

- 日期：2026-12-22
- 类型：功能

## 背景

邮件列表可以逐个点头像或用 X 勾选邮件、用标题里的勾选框全选，但没有键盘全选（Ctrl+A / ⌘A）和按住 Shift 点击连续勾选一段邮件的操作，整理多封邮件时不方便。

## 决策

- **Ctrl+A / ⌘A 全选可见邮件**：绑定 `mod+a`（macOS 为 ⌘A，其他平台 Ctrl+A）到当前列表的所有可见邮件，和标题左侧的全选框使用同一集合（当前已加载且通过视图过滤的行）；Drafts/Outbox 没有可勾选的邮件，列表为空时不产生勾选。该绑定在搜索输入框或写信正文等文本编辑控件获得焦点时让文本编辑自己处理，不影响输入框里的全选文字。
- **Shift+Click 选择范围**：`CheckAnchor` 记住最近一次普通点击/取消勾选的邮件；按住 Shift 点击任意邮件行或头像时，用 `Listing::visible_messages_between` 取列表显示顺序中起点到终点之间的所有可见邮件（包含两端），加入已勾选集合；没有有效起点时把当前邮件设为起点并勾选。Shift 点击邮件行只勾选，不打开读信区。普通点击头像仍切换单封勾选并更新起点。
- 切换来源、视图过滤或搜索（`shown`）时同时清空勾选和 `CheckAnchor`；范围只覆盖当前可见会话行（折叠会话中隐藏的子邮件不算，与全选和“勾选全部”的语义一致）。

## 方案

- `crates/catmail-frontend/src/mailbox/list/model.rs`：新增 `Listing::visible_messages_between(from, to)` 及单测 `a_visible_message_range_follows_display_order`。
- `crates/catmail-gui/src/mailbox/listing.rs`：新增 `CheckAnchor` signal、`select_all_messages`、`clear_checked`、`select_range_to`，`toggle_checked` 更新起点，`shown` 重置起点。
- `crates/catmail-gui/src/mailbox/list/mod.rs`：`list_column` 绑定 `mod+a`，标题全选框复用 `select_all_messages` / `clear_checked`。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：`row_box` 和头像的 `on_press` 检查 `press.modifiers.shift` 调用 `select_range_to`，邮件行 Shift 点击不再打开邮件。
- `crates/catmail-gui/src/tests/reading.rs`：新增 `mod_a_checks_every_listed_message`、`shift_click_checks_a_range_of_messages`、`shift_click_on_an_avatar_checks_the_range` 三个无头测试，通过归档的服务器结果验证选择范围。
- 更新 `docs/architecture/gui.md` 的“勾选多封”说明。

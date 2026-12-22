# macOS 应用菜单加入 Settings…

- 日期：2026-12-22
- 类型：功能

## 背景

macOS 惯例是在应用名称菜单里有 Settings…（⌘,），方便直接从顶部菜单打开设置；此前只有主窗口的 `mod+,` 快捷键和侧栏齿轮按钮。

## 决策

- 在 `appkit::menu_bar` 的应用菜单里 About / Check for Updates… 之后、Hide 之前加入分隔线和 `menu.settings`（“Settings…”），绑定 ⌘, 并调用 `shell::show_settings`。
- `show_settings` 通过现有 `Asks` 队列发送新的 `Ask::Settings`，再 `open`/聚焦主窗口；主窗口的邮箱处理 `Ask::Settings` 调用 `settings::open(w)`。主窗口未打开时请求留在队列里，窗口打开后照样弹设置，窗口已打开时直接显示。
- 若确认/通知对话框正开着就忽略 `Ask::Settings`，避免设置盖住必须回答的对话框（macOS 应用菜单的 ⌘, 会绕过窗口层的快捷键守卫）。
- 四种语言的 `menu.settings` 文案同步补齐。

## 方案

- `crates/catmail-frontend/src/mailbox/asks.rs`：`Ask::Settings`。
- `crates/catmail-gui/src/shell/mod.rs`：`show_settings()`；`crates/catmail-gui/src/mailbox/mod.rs`：处理 `Ask::Settings`；`crates/catmail-gui/src/form.rs`：`question_open`；`crates/catmail-gui/src/shell/appkit.rs`：应用菜单项与快捷键。
- `crates/catmail-gui/src/tests/settings.rs`、`tests/folders.rs`：验证菜单命令打开设置，且不会盖住确认对话框。
- 更新 `docs/architecture/gui.md`。

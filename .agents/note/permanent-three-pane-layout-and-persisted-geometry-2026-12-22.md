# 永久三栏并记住栏宽与窗口位置

- 日期：2026-12-22
- 类型：功能

## 背景

原来的三栏在未选中邮件时让列表占满窗口宽度、使用单行行形，选中邮件后列表变窄、切换成两行并让读信区从右侧
滑入；关闭时反向执行。用户要求像 Apple Mail 一样保持固定的三栏，未选中邮件时右侧显示 "No Message Selected"，
切到 All Inboxes 或账户时列表宽度不能跳动，并且退出再打开后保留侧栏宽度、列表宽度和窗口大小与位置。

## 决策

- **永久三栏**：移除读信区开合状态（`ListOpen` / `PaneOpen`）和整套开合动画、滚动锚定与单行行形；列表始终为固定
  宽度、始终使用两行行形，行高不随选中变化。读信区始终挂在右侧并保持 WebView 常驻，草稿和发件箱面板只在选中
  相应行时作为覆盖层盖在读信区上。
- **空读信区**：没有选中邮件时读信区隐藏工具栏，显示本地化的 "No Message Selected" 覆盖层；底层 WebView 继续
  载入空白页以保持渲染进程。Esc 或返回按钮清空选择后回到该提示。
- **保留通知跳转滚动**：删除变形用的锚定逻辑后，仅对尚未挂载的选中行（如通知指向列表下方）保留一个轻量的
  `reveal_selection`，晚一帧检查锚点是否挂载，未挂载才滚到视口中央，已显示的行不动。
- **宽度持久化**：在 `catmail_frontend::settings` 新增 `layout::PaneWidths`，范围为侧栏 192–384 pt、列表 256–640 pt，
  加载时夹紧并忽略非有限值。拖动手柄只更新窗口内 signal，`on_drag_end` 写回设置；每个新窗口从设置读取初始宽度。
- **窗口位置持久化**：`catmail_frontend::settings::layout` 定义独立于 nsh 的 `WindowPlacement` / `WindowMode` /
  `WindowBounds` 等可序列化类型（JSON 形状与 nsh 一致），存入 `Settings::window_placement`。主窗口打开时通过 nsh
  的 `set_placement` 恢复；监听 `on_bounds_change`、`on_mode_change` 并在关窗时写回 `state().placement`（含最大化 /
  全屏时保留的普通 bounds），避免只在内存中恢复。
- **测试**：`layout.rs` 单测范围夹紧、合法性与 JSON 形状；`settings` 单测覆盖往返读写、部分损坏字段回退默认；
  无头 GUI 测试验证拖宽后的栏宽和会话内缩放窗口后的 placement 在关闭并重开主窗口后恢复，以及选择 / 清除邮件时
  栏宽不变并显示 "No Message Selected"。

## 方案

- `crates/catmail-frontend/src/settings/layout.rs`：栏宽常量与范围、`PaneWidths`、窗口位置类型及单测。
- `crates/catmail-frontend/src/settings/mod.rs`：`Settings` 增加 `panes` 和 `window_placement`，更新读写测试。
- `crates/catmail-gui/src/mailbox/panes.rs`：重写为固定侧栏 / 列表宽度加剩余宽度读信区的三栏，拖动手柄加测试
  marker，拖动结束持久化；草稿 / 发件箱改为覆盖读信区。
- `crates/catmail-gui/src/mailbox/list/{mod.rs,rows.rs}`：移除开合状态、变形与单行行形，保留两行行形和未挂载行的
  `reveal_selection`。
- `crates/catmail-gui/src/mailbox/reader/view.rs`：空状态覆盖层与工具栏隐藏。
- `crates/catmail-gui/src/motion.rs`、`mailbox/listing.rs`：移除不再使用的 `still_rows` / `glide_when` / `glide_over` /
  `meter_frames`。
- `crates/catmail-gui/src/shell/app.rs`：恢复与保存主窗口 placement 的转换和监听。
- `crates/catmail-gui/locales/*.json`：四种语言加入 `reader.no_message_selected`。
- `crates/catmail-gui/src/tests/{layout.rs,reading.rs,mod.rs}`：新增持久化 / 拖宽测试，改写原来的开合动画测试。
- `docs/architecture/gui.md`、`crates/catmail-gui/ROADMAP.md`：更新布局、设置持久化与调试说明。

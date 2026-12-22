# 刷新应用图标未读角标

- 日期：2026-12-22
- 类型：功能

## 背景

托盘已经显示未收件箱未读数（macOS 菜单栏标题、Linux/Windows 托盘图标上的角标），但应用图标本身只在 macOS
收到 Dock 角标，且计数刷新依赖侧栏刷新事件；用户希望未读计数变化时，macOS Dock 或 Windows/Linux
面板/任务栏上的应用图标也显示带数量的角标。

## 决策

- **所有平台都调用 nsh 的 `set_badge(unread)`**：macOS 设 `NSDockTile` 角标，Windows 设任务栏按钮覆盖图标，
  Linux 发 Unity LauncherEntry 计数；不支持的桌面环境会忽略。托盘图标原有的数字（macOS 菜单栏标题、
  其他平台 SVG 角标）保留，两处用同一个未收件箱未读数。
- **沿用现有侧栏刷新事件**：`Refresh::after(..).sidebar` 已经覆盖 `MessagesChanged`（新邮件与它成对发出）、
  文件夹/账户变化和事件队列溢出（`Lagged` 读为 `None`），不再为 `NewMail` 单独加触发条件或重新计数的辅助函数。
- 计数仍用 `MailClient::count_unread_in_inboxes`，通过 `Coalesce` 合并并发请求；读到 0 时调用
  `set_badge(0)` 清除角标。未选“只统计新到邮件”，沿用邮箱客户端惯例显示 Inbox 当前未读数。

## 方案

- `crates/catmail-gui/src/system/tray/mod.rs`：保留原 `Refresh::after(event.as_ref(), None, &[]).sidebar` 判断；
  `show` 不再只给 `Panel::MenuBar` 调 `set_badge`，改为每次更新托盘同时设置应用图标角标，并更新模块与函数说明。
- `docs/architecture/background.md`：托盘一节把应用图标角标写成与“未读计数”“图标”并列的独立条目，说明三平台
  `set_badge` 行为。
- `crates/catmail-gui/ROADMAP.md`：P9 托盘项补充未读计数更新时的应用图标角标。

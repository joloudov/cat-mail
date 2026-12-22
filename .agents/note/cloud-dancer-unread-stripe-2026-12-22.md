# 未读邮件行左侧的 Cloud Dancer 竖条

- 日期：2026-12-22
- 类型：功能

## 背景

列表里的未读状态只靠字重区分；用户要求在未读邮件左侧加一条 Cloud Dancer 颜色（Pantone 11-4201，#F0EEE9）、
高度占行高 70–80% 的竖条。

## 决策

- 用绝对定位放在邮件行内左侧：3 pt 宽、上下各留 12.5%（高度正好 75%）、圆角 1.5 pt，颜色 `#F0EEE9` 在浅色和
  深色外观下保持一致；仅未读（`Flags::SEEN` 缺失）的 `Row::Message` 显示，草稿/发件箱和其他行类型不加。
- 颜色集中在 `shell::theme::unread_mark`，以解析后的 `Hsla` 同时给 light/dark，避免受主题调色影响。

## 方案

- `crates/catmail-gui/src/shell/theme.rs`：`unread_mark()` 与颜色单测。
- `crates/catmail-gui/src/mailbox/list/rows.rs`：邮件行容器设为 relative，未读时插入 `id:unread-mark` 竖条；行容器
  增加 `id:row-box` 供测试量高度。
- `crates/catmail-gui/src/tests/rows.rs`：测试竖条位于左侧、高度占行高 70–80%、宽度约 3 pt。
- `docs/architecture/gui.md`：补充未读竖条说明。

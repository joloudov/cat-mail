# 未读邮件行左侧的主题蓝竖条

- 日期：2026-12-22
- 类型：功能

## 背景

列表里的未读状态只靠字重区分；用户要求在未读邮件左侧加一条竖条，高度为行高一半，颜色用选中侧栏分组/文件夹
时图标和文字的那种蓝色，顶端对齐发件人名字文字的顶部。

## 决策

- 用绝对定位放在邮件行内左侧：3 pt 宽、高 50%、`top: 8pt`（对齐内容区上内边距后的发件人名字文字顶部），圆角
  1.5 pt；颜色直接取 `theme().primary`，随主题变化并与选中侧栏行的图标/文字同色。仅未读（`Flags::SEEN` 缺失）
  的 `Row::Message` 显示，草稿/发件箱和其他行类型不加。

## 方案

- `crates/catmail-gui/src/mailbox/list/rows.rs`：邮件行容器设为 relative，未读时插入 `id:unread-mark` 竖条；行容器
  增加 `id:row-box` 供测试量高度。
- `crates/catmail-gui/src/tests/rows.rs`：测试竖条位于左侧、高度占行高约 50%、顶端与发件人文字顶部一致。
- `docs/architecture/gui.md`：补充未读竖条说明。

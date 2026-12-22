# Accounts 小节标题下移半行

- 日期：2026-12-22
- 类型：修复

## 背景

Accounts 标题左对齐后紧贴上面的根分组，视觉上位置偏高，用户要求下移约半行。

## 方案

- `crates/catmail-gui/src/mailbox/sidebar.rs`：`accounts_header` 增加 `mt(px(8.0))`（半行左右的上边距），
  左侧文字和右侧折叠箭头一起下移，可点击区域和悬停背景不变。

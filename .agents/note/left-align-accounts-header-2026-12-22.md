# Accounts 小节标题改为左对齐

- 日期：2026-12-22
- 类型：修复

## 背景

上一步给 Accounts 标题加了折叠箭头，但沿用了原 `title()` 的居中排版，用户发现标题居中而账户名和其他行都靠左，
看起来不齐。

## 决策

- Accounts 标题去掉左侧占位和 `text_center`，改为与账户标题相同的左内边距（`px(8)`），文字 `flex_1` 靠左，
  右侧折叠按钮保持原位。`Labels` 小标题仍用原来的居中 `title()`。

## 方案

- `crates/catmail-gui/src/mailbox/sidebar.rs`：`accounts_header` 去掉占位与居中。
- `crates/catmail-gui/src/tests/folders.rs`：Accounts 测试断言标题左边缘与账户邮箱左边缘对齐。

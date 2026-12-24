# 收件人自动补全

- 日期：2026-12-22（2026-12-24 审查后修改）
- 类型：功能

## 背景

写收件人时只能手输地址；需要从历史邮件、草稿以及自己的发件身份里给出建议。

## 决策

- **地址簿开窗时读一次，之后在内存里过滤。** 最初每次输入都防抖后查询引擎：旧结果会留在屏幕上，这时按 Enter 会把刚输完的
  地址换成别人；每次查询还要把所有邮件排序四遍（10 万封约 250 ms）。同步过滤没有过期结果，也不需要防抖。
- **Enter 只取高亮的一项。** 默认高亮第一项；输入的已经是完整地址时不高亮，除非用方向键选，否则 Enter 不改动它。
- **写过信的人排在前面**，其次才看出现次数，否则群发邮件会排到前面。不读垃圾邮件、已删除和服务器上的草稿（可能只写了一半）。
- 拆分地址用 `parse_addresses` 的规则（公开为 `split_addresses`），带引号的姓名（`"Doe, Jane"`）不会被拆坏。
- 没有用 nsh 的 `Combobox`：它的选择会替换整个输入框的值，而这里一栏有多个地址。
- 没有为此加索引：找出最近的邮件要扫一遍全部邮件（合成数据 10 万封约 70 ms），但每次开窗只在后台读一次，不值得让每次
  同步多维护一个索引。

## 方案

- `catmail-store`：`Messages::address_book`、`Drafts::address_book`。
- `catmail-core`：`MailClient::address_book` 合并、排序（`drafts/address_book.rs`）。
- `catmail-frontend`：`composer/recipients.rs` 的 `Suggestions` 持有地址簿、当前栏和建议，负责过滤、高亮和补全。
- `catmail-gui`：写信窗口的建议列表；方向键、Enter、Escape、点击，失焦时收起。To/Cc/Bcc 改为受控 `value`，主题不变。
- 测试：各层的单元测试；`tests/writing.rs` 覆盖点击、Enter、完整地址不被替换、Escape 和失焦。

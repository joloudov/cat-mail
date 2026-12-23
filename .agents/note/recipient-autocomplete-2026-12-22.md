# 收件人自动补全

- 日期：2026-12-22
- 类型：功能

## 背景

写收件人时只能手输地址；需要从历史邮件、草稿以及自己的发件身份里给出联系建议。

## 决策

- 引擎读取本地数据生成建议，不访问网络：最近 3000 封邮件的 From/To/Cc/Reply-To、最近 1000 份草稿的 To/Cc/Bcc 以及所有账户身份，按地址去重、统计出现次数，按前缀匹配优先和出现频率排序。
- GUI 在 To/Cc/Bcc 输入框按最后一个逗号/分号后的词做 120 ms 防抖查询；建议列表显示姓名与地址，点击或按 Enter 用 `Name <addr>` 替换当前词并聚焦该栏，不改变其他已输入地址。
- 表头输入框全部改为受控 `value`，写入 `Typed` 后输入框立即反映补全结果。

## 方案

- `catmail-store/src/messages/lists.rs` 增加 `Messages::address_book`；`catmail-store/src/drafts.rs` 增加 `Drafts::address_book`。
- `MailClient::suggest_recipients` 聚合、过滤和排序返回 `Address` 列表。
- `catmail-gui/src/windows/composer/mod.rs`/`view.rs` 维护 `SuggestionState`、防抖任务、下拉建议视图和选择逻辑；`crates/catmail-gui/src/tests/writing.rs` 覆盖输入 `bo` 后选中 `Bob <bob@example.com>`。

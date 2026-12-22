# 去掉“Server saves to Sent”开关和 Accounts 里的“Add sending address”

- 日期：2026-12-22
- 类型：重构

## 背景

Settings › Accounts 出现了技术性的“Server saves to Sent”开关，每个账户下还有常驻的“Add sending address”。用户要求去掉手动开关，让引擎自己判断服务器是否自动保存已发送；普通账户界面也不应放添加额外发件地址的入口。

## 决策

- 删除用户覆盖项 `Identity.saves_sent`、`MailClient::set_identity_saves_sent`、CLI `identity saves-sent`、GUI 开关及文案；`Identity::server_saves_sent` 只按服务商/登录/域名自动推断（Gmail、Exchange Online 等）。旧数据库的 `identities.saves_sent` 列保留但不再读取，不修改已发布迁移。
- `identity list` 的表格和 JSON 去掉自动推断的 `SAVES SENT` / `server_saves_sent_auto` 信息。
- Settings › Accounts 移除“Add sending address”按钮、GUI 添加发件身份对话框及已无用的表单模型；CLI `identity add` 与引擎 API 仍保留额外发件身份能力。
- 同步更新架构文档并删除只测试手动开关的测试；保留 Gmail 自动跳过 APPEND 的测试。

## 方案

- `crates/catmail-types/src/account.rs`、`crates/catmail-store/src/identities.rs`、`crates/catmail-core/src/client/mod.rs`：移除覆盖字段、存储方法和门面 API。
- `crates/catmail-gui/src/windows/settings/accounts.rs`、`windows/login.rs`、`mailbox/mod.rs`、`crates/catmail-frontend/src/login.rs`、`settings/accounts.rs`：移除开关、按钮、对话框和表单；四种语言删对应文案。
- `crates/catmail-cli/src/cmd/identity.rs`、`json.rs`、`output.rs`：移除 `identity saves-sent` 及相关字段/列。
- `docs/architecture/gui.md`、`sending.md`、`oauth.md`、`cli.md`：同步说明。

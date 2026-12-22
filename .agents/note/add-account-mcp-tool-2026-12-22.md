# MCP 添加账户工具

- 日期：2026-12-22
- 类型：功能

## 背景

MCP 有读取、整理、草稿、发信等工具，但没有添加邮箱账户的工具，agent 无法转发用户添加账户的请求；只能回到 GUI 设置或停掉 `catmail serve` 后执行 `catmail account add`。

## 决策

- 新增工具 `add_account`，仅放在最高权限层 `send_unasked`（该层同时授予直接把 `send_draft` 发出去），`send` 及以下层看不到也调不了。`send_unasked` 的界面标签同步改成“完全访问（含无需确认发送）”。
- 支持密码认证的 IMAP/SMTP 账户：参数含邮箱、可选用户名/显示名、密码、IMAP/SMTP 主机、可选端口与安全方式（`tls`/`starttls`/`plain`，缺省 tls 并使用该方式默认端口）。添加时用 `Verify::Login` 先登录 IMAP 和 SMTP，验证失败不写账户和密钥环；OAuth 仍走 GUI/CLI 的浏览器流程。
- 限定账户范围的令牌只能添加 `Access::allows` 允许的地址，未限定的令牌可添加任意地址；新账户加入后下次调用会按令牌范围解析到它。
- 密码从不写日志：`tools::kept` 对 `add_account` 只保留邮箱、用户名、显示名和 IMAP/SMTP 主机，密码与安全方式按默认规则替换成字数。审计日志仍记录工具名、令牌名、参数与结果分类。
- 添加成功后返回与 `list_accounts` 相同的 `AccountOut`，包含新账户的 id、地址、发件身份和初始计数。

## 方案

- `crates/catmail-mcp/src/tools/accounts.rs`（新）：`AddAccountParams`、`SecurityIn` 与 `add_account` 工具，校验令牌的地址范围后调用 `MailClient::add_account(..., Verify::Login)`，再从 `overview` 生成 `AccountOut`；路由器通过 `account_tools()` 加进 `Mail::new`。
- `crates/catmail-mcp/src/tools/mod.rs`：`tier_of` 把 `add_account` 归到 `Tier::SendUnasked`；`kept("add_account")` 白名单不含 `password`；`Mail::new` 接入新路由。
- `crates/catmail-mcp/src/tests/accounts.rs`（新）：用 `FakeImap` + `FakeSmtp` 验证限定范围的令牌不能添加范围外地址、允许的地址可添加并同步读信、错误密码返回 `auth` 且不留账户；单测确认密码在日志里被脱敏。
- `crates/catmail-mcp/src/tests/server.rs`、`tools.snapshot.json`：更新工具快照与 `kept` 计数，验证 `add_account` 只在 `send_unasked` 出现。
- `crates/catmail-mcp/src/tools/mod.rs`、GUI 四种语言、`catmail` CLI 帮助、`docs/architecture/{mcp,cli}.md`：同步层级标签与文档说明。

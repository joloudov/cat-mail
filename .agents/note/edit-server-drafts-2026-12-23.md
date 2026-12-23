# 编辑服务器端草稿

- 日期：2026-12-23
- 类型：功能

## 背景

Drafts 列表同时显示本机草稿和服务器 Drafts 文件夹里由其他客户端或脚本创建的草稿，但后者此前只是普通邮件行：
可以读、移动、删除，没有 Edit。服务器才是草稿的真实来源，本机 `drafts` 表只是编辑、附件和发送队列使用的工作副本；
因此所有出现在 Drafts 里的草稿都应能编辑，而不能把“服务器草稿只读”暴露给用户。

## 决策

- 服务器 Drafts 中的草稿在选中后，右栏工具栏显示 **Edit**（与本地草稿一致）；普通文件夹里的邮件不显示。
- `MailClient::import_server_draft` 负责导入：只接受账户 Drafts 文件夹（Gmail 上是 Drafts 标签）里且不是本机草稿
  副本的消息；取完整原始 MIME，解析 From、To、Cc、Bcc、Subject、In-Reply-To、References、纯文本/HTML 正文、
  内嵌图片和普通附件。
- From 匹配到现有身份时沿用该身份，否则使用账户默认身份；附件沿用普通草稿的大小上限并保留 `Content-ID`。
- 写事务创建本地草稿及其附件，并把原服务器邮件记为新草稿的前一份服务器副本（`remote_*` 与 `remote_message_id`，
  本地 revision 比记录高）：不在导入时删除原邮件。随后发 `DraftsChanged` 唤醒同步，普通上传流程先上传新副本，
  上传成功后才按位置删除旧副本；上传被拒时原草稿仍在服务器上。
- Gmail 的邮件存在 All Mail、Drafts 是标签，导入只接受带有效 Message-ID 的原邮件，在 Drafts 标签中按 Message-ID
  查到它的标签 UID 作为旧副本，删除也在标签上进行。
- 写了一半或解析不出的收件人会拒绝整个导入，不会丢弃地址或删除原邮件。原草稿的正文整体进入可编辑 `DraftBody`，
  不保留 `Quote` 分区（否则重新发送会重复引文）。
- 编辑入口复用写信窗口的 `ComposeFrom::ServerDraft`：打开前先导入，再像 `ComposeFrom::Draft` 一样打开现成草稿并
  持有 `EditMark`；列表里的 Enter/双击也走同一导入。

## 方案

- `catmail-proto/src/mime`：新增 `parse_draft` / `ParsedDraft`，复用现有 MIME 清理和附件解码，额外读取 `From`、`Bcc`；
  严格解析地址，未写完的地址使解析失败。
- `catmail-store/src/drafts.rs`：`DraftReply.message` 改为可选，导入草稿可以只保留 `In-Reply-To`/`References` 而不关联
  本地被回复邮件；新增 `record_previous_copy` 把原服务器位置记为前一版副本并推进本地 revision。
- `catmail-core/src/drafts/mod.rs`：实现 `import_server_draft`，使用 `body::raw_message`、`parse_draft`、现有附件上限，
  在普通写事务中创建本地草稿并通过 `Drafts::record_previous_copy` 记录原服务器副本；
  `MailClient::import_server_draft` 暴露接口。
- `catmail-frontend/src/composer/mod.rs`：`ComposeFrom::ServerDraft(MessageId)`，打开时先导入，且视为已有草稿（不自动删除）；
  `OpenComposers` 按 `ComposeFrom` 记录正在打开的窗口，避免重复导入或重复开窗。
- `catmail-gui/src/mailbox/reader/view.rs`、`listing.rs`、`list/mod.rs`：Drafts 列表中选中服务器草稿时，右栏工具栏显示
  Edit；Enter/双击编辑同一消息。
- 文档：`docs/architecture/gui.md`、`docs/architecture/sending.md`；测试：`catmail-core/tests/drafts.rs`（保留 Bcc、
  线程头、HTML、附件，替换服务器副本并可继续编辑；上传被拒时保留原草稿；未写完收件人和非 Drafts 邮件拒绝），
  `catmail-core/tests/gmail.rs`（Gmail 草稿导入并在 Drafts 标签替换旧副本），`catmail-gui/src/tests/drafts.rs`（Edit
  打开写信窗口）。

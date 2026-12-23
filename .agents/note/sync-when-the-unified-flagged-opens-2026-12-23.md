# 打开统一的 Flagged 时同步

- 日期：2026-12-23
- 类型：修复

## 背景

Issue #529。多账户侧栏顶部的 Flagged 按 `\Flagged` 标记列邮件，不对应任何文件夹，`Place::folders` 返回空，所以选中它时
什么也不同步。后台同步在两次完整同步之间只盯 INBOX，其他客户端给别的文件夹里的邮件加、去旗标，最多要等 15 分钟才看得到；
而打开其他文件夹超过 60 秒没同步就会同步一次。

## 决策

- 请求一次完整同步，而不是新写一种只对账 flags 的同步：新加的旗标可能在任何文件夹里，两者都要逐个 EXAMINE，有 CONDSTORE 时
  没变化的文件夹开销一样小；完整同步还走后台任务已有的连接、锁、退避和进度显示。
- 限频沿用打开文件夹的 60 秒（`SYNC_ON_OPEN_AFTER`）：定得更长，在手机上加了旗标马上来看仍然看不到。
- 登录被拒、超出下载限额的账户跳过，等它们自己的退避。`sync_now` 允许试探超限的账户，因为那是用户明确要求的，打开一个
  位置不算。连不上服务器的账户立即再试一次，和打开文件夹一样。
- 打开普通文件夹（`sync_folder`）原来不看退避，每点一个文件夹就多一次失败的登录，一并改成同样跳过。代价是登录被拒的原因在服务器一侧
  消除后，打开文件夹不再能提前恢复，要等后台同步下次重试或重新输入密码。应用规则是用户明确要求的，照常尝试。
- 正在进行的完整同步（定时的、唤醒后的不置 `syncing`）只要是 60 秒内开始的就算数，否则唤醒后马上打开 Flagged 会让每个账户同步两遍。
  `sync_now` 仍然补一轮。
- 全局搜索不一起处理：本机没有的邮件已经由服务器搜索去找，每次搜索都完整同步太重。

## 方案

- `catmail-core`：`MailClient::sync_if_older(max_age)` 与 `sync_now` 共用 `ask_to_sync`，由 `Engine::sync_due` 决定哪些账户
  要同步（上次完整同步的单调时刻、是否在退避、`Engine::begin_full_sync` 记下的正在进行的完整同步）。`sync::sync_one_replayed` 拿到同步锁之后查 `waits_out`
  （同时打开的几个文件夹排着队，拿锁前查会各登录一次），`max_age` 为 `None`（应用规则）时不查。
- `catmail-types`：`UnifiedFolder::spans_folders`，列表重读（`Source`）和打开时同步（`Place`）都用它。`catmail-frontend`：
  `Place::spans_folders`。`catmail-gui` 的 `sidebar::select` 选中这样的位置时调用，失败只记日志。
- 测试：`tests/watch.rs` 的 `syncing_if_older_syncs_every_folder_unless_just_synced`、
  `syncing_if_older_is_answered_by_a_full_sync_under_way`、`syncing_if_older_leaves_an_account_over_its_limit_alone`；
  `tests/sync/main.rs` 的 `sync_folder_leaves_an_account_waiting_out_a_failure_alone`、
  `folder_syncs_queued_behind_a_rejected_login_dont_log_in_again`；GUI 的
  `opening_flagged_syncs_an_account_not_synced_lately`（去掉调用时失败）。
- 文档：`docs/architecture/sync.md`、`gui.md`。

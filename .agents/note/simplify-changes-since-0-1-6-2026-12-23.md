# 整理 0.1.6 以来合入的改动

- 日期：2026-12-23
- 类型：重构

## 背景

0.1.6 之后合入的 10 个 PR（服务器草稿、统一文件夹、隐藏的 Gmail 标签、打开 Flagged 时同步等）改到了同一批模块，放在一起看
有重复的规则和遗留的代码，还有一处查询比预想的慢。

## 决策

- **`Drafts::copies` 用 `CROSS JOIN` 固定连接顺序**：库里没有统计信息（不跑 `ANALYZE`），SQLite 会先读账户的全部邮件再去对
  `Message-ID`，10 万封时一次约 33 ms，而它每次读侧栏、每次自动保存草稿都要跑。固定顺序后按索引逐个查，约 0.01 ms。
- **`Source` 改成 `Place(Place)` 或 `Search`**：原来把 `Place` 的四种又列一遍，`shown_in`、`spans_folders` 的规则也写了两遍。
- **去掉 `missed_events`**：`SidebarModel::start_read` 已经作废还没返回的草稿计数，漏掉事件时总会重读侧栏，不用另外标记。
- 没有改的：
  - `list_inboxes` 不并入 `list_unified`：前者按 `special_folder` 选 INBOX，包括对 IMAP 隐藏的，后者只看列出的文件夹。
  - `LIST_STARRED` 与 `LIST_FLAGGED` 不合并：前者不依赖 `accounts.mode`，合并会改变行为。
  - 选中位置时同步什么仍由 `sidebar::select` 决定：移到 `catmail-frontend` 要为一个调用方多一个类型。

## 方案

- `catmail-store`：`COPIES`；测试 `copies_are_looked_up_in_an_index` 核对查询计划，`pages_seek_in_their_index` 补上归档和旗标的四个查询。
- `catmail-types`：`UnifiedFolder::listed_for`（几个账户才列统一文件夹，引擎和侧栏共用）、`Folder::segments`；`gathered` 公开，
  去掉 `leaf`。
- `catmail-core`：`list_server_drafts` 复用 `special_folders` 和 `list_merged`；不同账户里日期相同的草稿因此按 ID 排，和其他列表一致。
- `catmail-frontend`：`drafts_and_outbox` 供统一的一组和各账户共用。
- `catmail-gui`：`listing::selected_place`。
- `catmail-html`：视口单位先去掉 `s` / `l` / `d` 前缀再比较，结果不变，不改 `CONTENT_VERSION`。
- 测试辅助：`test_support::add_fake_account`、`Env::new_draft`。

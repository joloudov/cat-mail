# 多开 19 条 korsai 规则，修掉它们报出的问题

- Date: 2026-12-25
- Type: refactor

## Background

换到 korsai 时只开了从 deslop-please 移植来的 5 条结构规则（见 `switch-structure-check-to-korsai-2026-12-24.md`）。其余 32 条在本仓库全开约 500 条，逐条看过之后，有 19 条要么没有发现，要么只有几处值得修的问题，可以直接开。

## Decisions

- 开的 19 条：没有发现的 13 条（`held-across-await`、`test-only-api`、`single-impl-trait`、`forwarding-wrapper`、`log-and-swallow`、`fake-implementation`、`inert-config-field`、`stringly-matched-error`、`unshared-pointer`、`impl-away-from-type`、`accessor-beside-pub-field`、`synonym-function`、`dependency-for-one-item`），和修几处就干净的 6 条（`duplicate-body`、`needless-clone`、`needless-owned-param`、`error-source-erasure`、`detached-fallible-task`、`unwired-code`）。新规则的发现全部修掉，不进基线。
- `unwired-code` 对 `catmail-testkit` 关掉：它是只给测试用的 crate，生产代码本来就不调用。
- 没开的：`blocking-in-async` 要先把 `Runtime::run_blocking`、`task::blocking`、`Engine::read` / `write` 这些转移函数声明给 korsai，再看剩下的；`time-in-test` 的多数发现是连假服务器的测试，暂停时钟用不上。`panic-reachable-from-pub`、`bool-literal-argument`、`silent-error`、`shim-reexport`（与“前端只依赖 core”的转出口冲突）、`single-instantiation-generic`、`stringly-error` 等量大或与现有设计冲突，不开。
- 三处重复函数的归属：
  - Unix 时间转 UTC RFC 3339（CLI 的 `--json` 和 MCP 的输出各有一份）放进 `catmail_core::display`，和其他前端共用的格式化在一起。
  - “删除文件，不存在不算错”有四份（store 的 blob、core 的图片缓存和恢复、frontend 的 `fs`）。留 store 的 `remove_if_exists` 一份并公开，core 像 `create_private_dir` 一样转出给前端。
- 迁移失败的错误新增 `Error::MigrationSql`，把 `rusqlite::Error` 留作 `source`；显示的文字不变。
- 顺手修掉基线里两条便宜的 `field-leak`：`Folds::unfold_all` 改成私有字段加方法；`WritesHeld` 的 `Drop` 不再直接改 `TestSecrets` 的状态，改为调 `TestSecrets::release_writes`。基线从 14 条减到 12 条。

## Implementation

- `Cargo.toml`：`[workspace.metadata.korsai]` 的 `only` 加 19 条；`rules.unwired-code.exclude_packages`。
- `catmail-core/src/display.rs`：`rfc3339`；`catmail-cli/src/json.rs`、`catmail-mcp/src/output.rs` 改用它。
- `catmail-store/src/blob.rs`：`remove_if_exists` 公开（测试从 frontend 的 `fs` 搬来）；`image_cache.rs`、`backup/restore.rs`、frontend 的 autostart 和单实例 socket 改用它。
- `catmail-store/src/error.rs`、`schema/migrate.rs`：`MigrationSql`，测试断言错误带着 SQLite 的 source。
- `sync/mod.rs`：`sync_locations` 收 `&[FolderId]`。`gui/mailbox/draft.rs`、testkit 的 `handle`、Windows 更新检查的 `Watcher::check` / `install`（只有 Windows 的 CI 报出来）：去掉只读的克隆。`cli/.../sign_in.rs`：回收浏览器启动器的线程不再返回 `Result`。
- `.korsai-baseline.json`：去掉修好的两条。
- 验证：`korsai check --baseline .korsai-baseline.json` 通过（12 条在基线里），fmt、clippy、rustdoc、全量测试通过；macOS 在 CI 上没有新发现，Windows 多报的两处 `needless-clone` 已修（本地用 mingw 交叉 clippy 验证能编译）。

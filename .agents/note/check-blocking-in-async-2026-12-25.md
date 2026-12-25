# 开启 korsai 的 blocking-in-async

- Date: 2026-12-25
- Type: refactor

## Background

`blocking-in-async` 查的是 async 代码里（直接或经过最多 4 层同步调用）调到的阻塞操作：文件、`thread::sleep`、rusqlite 等。PR #561 开其他规则时把它留下了：不做配置时它在 Linux 上报 130 条，绝大多数是引擎里的 SQLite 调用，而这些调用其实都在 blocking 线程池上跑。korsai 认得 `tokio::task::spawn_blocking`，但认不出我们包在它外面的函数，于是把闭包里的调用算到了调用方头上。

## Decisions

- **把“接一个闭包、放到别的线程上跑”的函数声明成 offload**（`[workspace.metadata.korsai.models.blocking]`）：`task::blocking`、`Runtime::run_blocking`、`Engine::read` / `write` / `write_durable`，以及把闭包原样转给它们的几个函数（`ops::change` / `change_with`、`send::record` / `user_decision`、`sync::store_folders`、`connection::record_limit`、`MailClient::read` / `update_identity`），还有 GUI 的 `off_thread`。声明之后引擎一条都不剩，也就是说引擎里没有在 async 线程上直接碰数据库或文件的地方。以后新加这类函数要加进这个列表。
- **对 `catmail-cli` 关闭。** CLI 剩下的 14 条都是命令自己读文件、读终端（密码、正文、备份文件头）。命令和引擎共用一个多线程运行时，命令占住的只是其中一个线程，等的也只有命令自己。逐条包 `spawn_blocking` 没有收益。
- **剩下 5 条用行内忽略，不进基线。** 更新检查线程里的 `thread::sleep`（那个线程不跑别的任务）、只在调试页面渲染时读的 `CATMAIL_GUI_HTML`，以及三个经过 `in_flatpak`（对 `/.flatpak-info` 的一次 stat）的 async 函数。传递发现报在 async 函数上，在 `in_flatpak` 里写忽略不起作用，所以忽略写在三个调用方上。试过把结果缓存在 `LazyLock` 里，korsai 仍然会跟进去，而且那样改只是为了让报告消失，没有保留。

## Implementation

- `Cargo.toml`：`only` 加上 `blocking-in-async`，加 offload 列表和对 `catmail-cli` 的排除。
- 5 处 `korsai-ignore[blocking-in-async]`：`frontend/system/update/linux.rs`、`gui/mailbox/reader/mod.rs`、`gui/shell/app.rs`、`gui/system/new_mail/linux.rs`、`gui/windows/backup.rs`。
- 没有改行为。Linux 上 `korsai check --baseline .korsai-baseline.json` 无发现；macOS、Windows 独有代码的结果看 CI。

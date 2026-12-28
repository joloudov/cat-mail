# macOS 的结构检查和 Clippy 改在 Linux runner 上交叉进行

- Date: 2026-12-27
- Type: refactor

## Background

GitHub 的 macOS runner 近期经常排不到，PR 的 `Module structure (macos-latest)` 和 `Clippy & Test (macos-latest)` 长时间 pending。结构检查、Clippy、Rustdoc 都只编译不运行，不需要真的在 macOS 上跑。

## Decisions

- macOS 的结构检查（korsai）、Clippy、Rustdoc 改在 `ubuntu-latest` 上以 `--target aarch64-apple-darwin` 进行；`cargo test` 仍在 `macos-latest` 上跑，那个任务不再做 Clippy 和 Rustdoc。
- 用 [`ShintoKosei/macos-cross-action`](https://github.com/ShintoKosei/macos-cross-action) 的 `actions/setup` 准备 macOS SDK（从苹果的 CDN 下载）和交叉 clang，按提交钉在 v1.1.0。这个仓库 2026-12-26 才建，所以只用它的 setup，不给任何密钥，不用它签名、打包；发布流程不变。
- korsai 的 action 没有 target 输入，改为手动下载它的发布包（校验 SHA-256）、`korsai setup --target` 装目标平台的标准库、`korsai check --target`。代价是发现的问题只在日志里，没有 PR 上的行内标注。版本和校验值要跟 `structure` 里钉的 action 一起改。
- 交叉的 Clippy 任务不加缓存：再多一份缓存会挤占仓库的 10 GB，从头编约 4 分钟。
- 考虑过在 Linux 上交叉编译测试、macOS 上只运行（`cargo nextest archive`）：仍要等 macOS runner，还要改掉 5 处编译期写死的路径并换测试运行器，没有做。
- 没有试去掉 macos-cross-action、只装 Rust target 能不能通过。

## Implementation

- `.github/workflows/ci.yml`：`structure` 的矩阵去掉 `macos-latest`；新增 `structure-macos`、`clippy-macos` 两个任务；`check` 在 macOS 上跳过 Clippy 和 Rustdoc，任务名改为 `Test (macos-latest)`。
- `AGENTS.md`：结构检查一段说明 macOS 是从 Linux 交叉检查的。
- 验证（PR #579 改矩阵之前的那次运行，新旧任务同一提交并存）：交叉的结构检查和 macOS runner 上的输出相同，都是 `no findings (1 suppressed, 12 baselined)`，Linux 上是 `5 suppressed`；交叉的 Clippy 日志里编到了 `nsh-platform-macos`、`objc2-app-kit`、`catmail-gui`，Clippy 和 Rustdoc 都通过。耗时：结构检查 2 分 59 秒，Clippy 加 Rustdoc 5 分 38 秒。

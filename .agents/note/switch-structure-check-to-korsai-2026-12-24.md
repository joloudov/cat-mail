# 模块结构检查从 deslop-please 换成 korsai

- Date: 2026-12-24
- Type: refactor

## Background

Rust 1.101 自带的 rust-analyzer 给 SCIP 符号多加了一层 target 命名空间（`lib/`、`bin/<name>/`），deslop-please 0.1.6 把它读成模块路径，`.deslop-please.allow` 的条目全部对不上，旧债被当成新问题。上游从 0.2.0 起改用 Tree-sitter，不再维护 0.1 的 rust-analyzer 后端；新后端在本仓库会漏掉约一半的存量条目（需要类型推断的地方），一直没有采用。

## Decisions

- 换成 [korsai](https://github.com/PfauLabs/korsai) 0.19.0。它在 rustc 里分析（rustc_driver，自带钉住的 nightly），名称和类型由编译器解析，不受 rust-analyzer 输出格式影响。
- 只启用从 deslop-please 移植过来的结构规则：`module-cycle`、`tangle`、`field-leak`、`wide-directory`、`long-file`，写在 `Cargo.toml` 的 `[workspace.metadata.korsai]`。korsai 的其余规则（全开时本仓库约 500 条，其中有不认识 `Runtime::run_blocking`、把 `catmail-testkit` 当死代码之类的误报）先不开，以后逐条评估。
- 接受两处变弱：korsai 没有 `shallow-module`（原列表 11 条）；它的 `field-leak` 只算从类型外部修改字段，原列表 34 条里有 24 条不再报。
- 三个平台各自在 CI 的 runner 上检查，本地只查当前平台。korsai 要真正编译每个配置，从一台主机交叉检查三个平台需要交叉编译 GUI 依赖的构建脚本，不做。
- 三个平台共用一份基线 `.korsai-baseline.json`：基线里对不上的条目不报错，所以可以是各平台结果的并集。`--write-baseline` 只写当前平台的结果，修掉条目后手工删行。
- 考虑过 fork deslop-please 0.1.6 自己修符号解析（规则不变，改动小），以及从零自己写；前者要长期维护一份上游已经放弃的后端，后者工作量主要在重做已有的模型，都没有采用。
- CI 不缓存 `target/korsai`：它和 cargo 的构建分开，每个平台再加约 1 GB 会把测试任务的缓存挤出仓库的 10 GB 额度。

## Implementation

- `Cargo.toml`：`[workspace.metadata.korsai]` 的 `only`。
- `.korsai-baseline.json`：14 条（12 条 `field-leak`，`tangle`、`long-file` 各 1 条），三个平台的结果相同，没有某个平台才有的条目。
- `flake.nix` / `flake.lock`：korsai 作为 flake input（`v0.19.0`，nixpkgs 跟随本仓库），放进默认开发环境；去掉 deslop-please 的构建。
- `.github/workflows/ci.yml`：`structure` 改成三个平台的矩阵，用 korsai 的 action（按提交钉住）；`nix.yml` 的 Dev shell 一步改查 `korsai`。
- 删除 `.deslop-please.allow`、`scripts/deslop.sh`；`AGENTS.md`、`docs/architecture.md` 改写对应说明；`docs/architecture/mcp.md` 和 `tools/mod.rs` 里解释 `#[tool_router]` 条目的说明随条目一起去掉。
- 验证：开发环境里 `korsai check --baseline .korsai-baseline.json` 通过；往基线副本里加一条不存在的条目仍然通过；CI 上三个平台的 `structure` 都是 `no findings (14 baselined)`。

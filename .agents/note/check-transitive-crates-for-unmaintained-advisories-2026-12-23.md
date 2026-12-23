# cargo deny 重新检查间接依赖是否无人维护

- 日期：2026-12-23
- 类型：修复

## 背景

cargo-deny 0.22.0 把 `advisories.unmaintained` 的默认值从 `all` 改成 `workspace`，只查直接依赖。CI 总是装最新版，
`deny.toml` 又没有写这一项，间接依赖的无人维护公告从此不再让检查失败，CI 也不报错，只对 4 条忽略（zbus 相关的
3 条和 chrono）警告 `advisory-not-detected`。dev shell 里的 0.20.2 还是旧默认值，本地看不出来。

## 决策

- 显式写 `unmaintained = "all"`，不再依赖默认值：无人维护的间接依赖也要失败，这是引入检查时的本意。
- 4 条忽略都保留：它们不是过期了，而是没有被检查到。

## 方案

- `deny.toml`：加上 `unmaintained = "all"`，改正注释。
- 验证：0.20.2 和 0.22.3 的 `cargo deny --locked check` 都通过，0.22.3 不再警告忽略未匹配；去掉忽略后 0.22.3
  报出这 4 条公告。

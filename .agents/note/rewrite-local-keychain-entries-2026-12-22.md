# 本地构建成功读取后重写钥匙串条目

- 日期：2026-12-22
- 类型：修复

## 背景

macOS 钥匙串条目的访问控制除 ACL 外还有 `partition_id` 列表。由 Developer ID 正式构建创建或用旧 ad hoc 构建访问过的条目记录的是 Apple 团队 ID / 旧 CDHash；本地自签名证书没有 Apple 团队 ID，分区 ID 退化为每个构建都变化的 CDHash，因此每次本地重新构建都会再次弹出输入钥匙串密码的窗口。仅固定 ACL requirement 不够。

## 决策

- 在 macOS 的 `KeyringSecrets::get` 成功读到密码后，用当前构建签名删除并重建该 keychain 条目：新条目由当前本地证书的稳定 requirement 保护，不含 legacy `partition_id`，后续用同一证书签名（同一 identifier）的本地构建可直接读取。删除前已经拿到密码，重建最多重试 3 次；成功后把 key 追加到数据目录的 `keychain-local-signing-done` 标记，避免重复重建。读取失败或提示取消时不改动条目。
- `MailClientBuilder` 的默认密钥库传入 data dir，构造带迁移逻辑和标记的 `KeyringSecrets`；测试显式注入的 `MemorySecrets` 不受影响。
- 本地签名钥匙串目录改为 `$HOME/Library/Application Support/Catmail-Local-Signing/`，避开 `security unlock-keychain` 对带多余空格路径的失败；沿用并复制现有同一个自签名身份（证书根 `4145f26f…`），不更换签名身份。

## 方案

- `crates/catmail-core/src/engine/secrets.rs`：`KeyringSecrets` 增加 macOS 迁移状态、`with_keychain_migration` 和 `migrate_keychain_entry`；`get` 成功后触发迁移。
- `crates/catmail-core/src/client/builder.rs`：`default_secrets(&Config)` 使用数据目录里的迁移标记。
- `packaging/macos/local-signing.sh`、`packaging/macos/build-dmg.sh`、`docs/architecture/packaging.md`：更新本地签名钥匙串目录和说明。
- 验证：先跑完整测试/检查；安装新构建后首次启动时用户允许旧条目的钥匙串访问，应用自动迁移；检查条目的 `partition_id` 不再存在并做一次不同 CDHash 的重建验证不再弹窗。

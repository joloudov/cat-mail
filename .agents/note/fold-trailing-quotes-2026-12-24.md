# 折叠邮件末尾的引用

- 日期：2026-12-24
- 类型：功能

## 背景

回复邮件末尾常带整段被引用的原信，长会话里占掉大部分阅读区域。原先把所有 `<blockquote>` 都当成引用，连转发和
嵌套引用也隐藏，而且依赖页面脚本，切换语言时标签不更新。

## 决策

- 折叠逻辑放在 `catmail-html` 的纯函数 `fold_trailing_quote`：输入清洗后的 HTML，输出插入原生
  `<details class="catmail-quote-fold">`、`<summary>` 和显示/隐藏标签的 HTML，不需要页面 JS。
- 只处理邮件末尾最外层的 `<blockquote>`，并把紧邻它前面的署名元素（可见文字以 `wrote:` 结尾，中间的空标签如
  `<br>` 一并包含）放进同一个折叠块。
- 引用前没有可见正文（转发）、引用后还有任何内容（行内回复）、找不到可识别的署名或结构解析不通过时保持原样。
- 只由读信区在渲染前调用；写信窗口的引文预览不折叠。`catmail-gui` 的读信区订阅当前语言，语言变化时重新生成
  页面，标签跟随切换。
- 清洗器允许 `details` / `summary`，页面基础样式提供展开/收起时切换两段标签文字的规则。

## 方案

- `catmail-html`：新增 `quotes.rs`（`fold_trailing_quote`、`QuoteLabels`），用 html5ever tokenizer 之外的轻量
  HTML 标记扫描定位末尾引用与署名；`sanitize.rs` 允许 `details`/`summary`；`lib.rs` 及 `catmail-core::html` 导出。
- `catmail-frontend/src/html/page.rs`：基础 CSS 增加引用折叠块的摘要与显示/隐藏切换样式。
- `catmail-gui/src/mailbox/reader/mod.rs`：读信区渲染前调用折叠；`follow_selection` 订阅语言键，语言变化重建页面。
  `catmail-gui/locales`：四种语言都加入 `reader.quotes.show` / `reader.quotes.hide`。
- `docs/architecture/gui.md`：记录折叠规则和语言刷新。
- 测试：`catmail-html` 单测覆盖尾部引用+署名、无可见正文、引用后有正文、无法识别的署名、标签转义、再次清洗后保留。

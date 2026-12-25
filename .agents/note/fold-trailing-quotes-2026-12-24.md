# 折叠回复末尾的引用

- 日期：2026-12-24
- 类型：功能（#556 的第 1 步）

## 背景

回复邮件末尾常带整段被引用的原信，长会话里占掉大部分阅读区域。#556 定下的做法：清洗之后的纯函数，把末尾最外层的
引用连同署名行包进原生 `<details>`，不需要页面脚本；拿不准就不折，因为漏折只是页面长一些，错折会藏起正文。

## 决策

- **只折回复。** 读信区只对有 `References` 头的邮件传入标签，通讯稿末尾恰好有一段引文不会被折。`catmail-html`
  不需要知道邮件头。
- **找"起点"，不是包住一个 blockquote。** 折叠的是从起点到最外层末尾引用结束的一段。引用后面不显示文字的内容
  （`<br>`、追踪图片）不妨碍折叠，留在折叠块外面。
- **按结构认署名，不按语言。** 起点是引用前紧邻的一行：单独一行、不超过 200 个字符、以 `:` 或 `：` 结尾
  （"wrote:"、"写道："、"schrieb:" 都是）；带 `gmail_attr` / `moz-cite-prefix` class 的不要求冒号；Apple Mail 把署名写在
  引用里面，只折引用本身。只认 `wrote:` 的写法对非英文界面的客户端都不生效，放弃。
- **署名必须是单独一行。** 回复正文和署名在同一个元素里（`<div>正文<br>On … wrote:</div>`）时整个元素会被当成
  署名折进去，所以多于一行就不折。纯文本同理：署名行前面要有空行，折成两行的署名分不清上一行是不是正文，不折。
- **位置用 tokenizer 加回读校验。** html5ever 的 tokenizer 不给字节位置，而要原样保留输入就得在原文上插入。做法是
  把每个 token 按清洗器的序列化写法还原，和原文逐段对上，得到每个节点的起止位置；对不上（输入不是清洗器的输出，
  或序列化写法变了）就不折。这样输出除了插入的标签与输入逐字节相同，也不需要手写标签扫描。考虑过解析成 DOM 再
  整体序列化：html5ever 0.40 没有现成的 DOM（`html2text` 带的是 0.27 的），要多一个依赖，放弃。
- **清洗器不放行 `details` / `summary`。** 折叠在清洗之后做，结果不再过清洗器；放行的话邮件自带的
  `<details open>` 会丢掉 `open` 变成默认收起，还能冒充折叠块。
- 写信窗口的引文预览不折。

## 方案

- `catmail-html/src/quotes.rs`：`fold_trailing_quote`、`plain_text_html`、`QuoteLabels`，经 `catmail_core::html` 导出。
  `Outline` 用 `tokens.rs` 的 tokenizer 建出带位置的节点；嵌套超过 256 层不处理。
- `catmail-frontend/src/html`：`BodyPages::page_with_quotes` 给读信区，`page` 不折；基础 CSS 加折叠块摘要和
  显示/隐藏两段文字的切换。
- `catmail-gui/src/mailbox/reader/mod.rs`：回复才传标签；`follow_selection` 订阅语言，切换语言重建页面。四种语言
  加 `reader.quotes.show` / `reader.quotes.hide`。
- `docs/architecture/gui.md`：折叠规则。
- 测试：`quotes.rs` 单测覆盖各客户端的写法（catmail 自己的回复、Gmail 中英文、Thunderbird、ProtonMail、Apple Mail）、
  不折的情况（转发、行内回复、正文和署名同一元素、没有署名、不是清洗器输出、嵌套过深）、实体和属性转义的回读、
  纯文本；每个用例都检查折叠只是插入标签。`page.rs` 单测覆盖传与不传标签。

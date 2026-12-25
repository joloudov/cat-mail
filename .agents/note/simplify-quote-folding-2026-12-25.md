# 精简引用折叠的实现

- 日期：2026-12-25
- 类型：重构

## 背景

#559（折叠回复末尾的引用）合并后做了一遍只看代码质量的整理：重复、可推导的状态、多余的分配和层次，不改行为。

## 决策

- **一个可选参数不值得三层同名函数。** `BodyPages::page` 和 `body_page` 直接收 `Option<QuoteLabels>`，去掉
  `page_with_quotes`、`make_page`、`body_page_with_quotes`；读信区不再把 `Option` 拆开再包回去。
- **`fold_trailing_quote` 返回 `Option<String>`。** 不折时不再把整份正文拷贝一遍，调用方也看得出折了没有。
- **折叠块依赖的 CSS 跟它的标记放在一起。** 显示/隐藏两个标签的规则移到 `catmail_html::QUOTE_FOLD_STYLE`，
  摘要的外观（边距、字号、指针）留在 `catmail-frontend` 的 `BASE_STYLE`。
- **没有做的：**
  - 给 `Outline::shows` 加按节点的缓存：重复扫描只在可见文字前堆着大量不可见节点时出现，且层数有 `MAX_DEPTH`
    封顶；改成不分配、遇到第一个可见字符就停的 `has_visible` 之后，不值得再添一份状态。
  - 把“只折回复”的判断从读信区视图挪进 `catmail-frontend`：现在只有一个调用方，等会话阅读（#550）需要时再挪。
  - `RAW_TEXT` 与 `tokens::after_start_tag` 的名单相同但回答的是两个问题（序列化器与分词器），不合并。

## 实现

- `catmail-html/src/quotes.rs`：
  - `Node` 去掉 `parent`；`trailing_quote` 返回（父节点，子节点下标），`line_above` 不必再回头找。
  - `Kind::Element` 存 `LocalName` 和 `marked`（class 是否标明署名行），`Kind::Text` 存分词器给的 `StrTendril`；
    `take` 按片段逐段比对，读回每个标签不再拼字符串。
  - `name`、`line` 两个小函数收掉重复的 `matches!` 和“新建字符串再填”的写法。
- `catmail-html/src/text.rs`：`has_visible`，与 `visible(s)` 是否剩下非空白字符等价。
- `catmail-gui/src/mailbox/reader/mod.rs`：订阅语言时读到的两个标签直接传给 `open_message`，不再读第二遍。
- 测试：去掉 `a_line_shared_with_the_reply_is_not_an_attribution` 里与
  `a_sentence_of_the_reply_that_ends_in_a_colon_is_not_an_attribution` 重复的一条（前面没有正文，规则失效时会被“转发不折”
  拦下，测不到规则），测试按剩下的内容改名为 `an_attribution_in_pieces_is_folded_from_where_it_starts`。
- 验证：原有测试不变（只按新签名调整调用），`cargo fmt`、clippy、rustdoc、korsai 和全部测试通过。

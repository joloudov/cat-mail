# 丢弃邮件里相对视口高度的 CSS，修复正文消失与选中卡顿

- 日期：2026-12-22
- 类型：修复

## 背景

打开部分 HTML 邮件（例如 Gmail 的引用回复）后，选择文字变得很慢，几秒后正文消失。系统日志显示 WebContent 进程
内存涨到 20 多 GB 后被 WebKit 因内存超限杀掉。诊断发现这些邮件的内联样式含 `min-height:100vh`：读信区的
web view 高度按页面报告的内容高度设置，而页面里元素的 `100vh` 又等于 web view 的高度，页面高度和 web view
高度形成正反馈，不断把页面撑高并占满内存。

## 决策

- 在 `catmail-html` 的 CSS 清洗里丢弃用到视口或容器高度单位的声明（`vh`、`vb`、`vmin`、`vmax`、`cqh`、`cqb`、
  `cqmin`、`cqmax` 及 `s` / `l` / `d` 变体，包括 `calc()` 内部），样式表、内联 `style` 和自定义属性都管到。`vi`、
  `cqi` 在竖排（`writing-mode: vertical-rl`）时就是高度，也丢；`vw`、`cqw` 不影响页面高度，保留。
- 按视口高度的 `@media`（`height`、`aspect-ratio`、`orientation` 及 `min-` / `max-`）整块丢弃：它切换的规则改变
  页面高度，又让查询反过来，高度来回跳。`device-height` 是屏幕的高度，不跟着页面变，保留。
- 值里的 `attr()` 和 `if()` 整条丢弃：`attr(width vh)` 能拼出高度单位，`if(media(…))` 能查询高度，都绕得过上面的
  检查，邮件里又几乎不用。
- `CONTENT_VERSION` 6 → 7：清洗收紧一律升。读信区每次打开都会重新清洗（`serve_images`），不升也显示正常，但
  存下的 HTML 还会原样用在别处：回复时发出去的引文只重洗样式表，不重洗内联样式；CLI 直接输出存下的 HTML。

## 方案

- `crates/catmail-html/src/css.rs`：`depends_on_viewport_height` 认出值里的单位和函数，`tests_viewport_height` 认出
  媒体特性，都在 `copy` 里按 `Context` 检查；原来的 `Context::Prelude` 拆成 `Media` 和 `Supports`，`@supports` 只问
  支不支持某个属性，不受影响。
- `crates/catmail-html/src/images.rs`：新增测试确认旧存储 HTML 经 `serve_images` 重新清洗后去掉 `100vh`。
- `crates/catmail-proto/src/mime/content.rs`：升版本，指纹语料加入 `VIEWPORT_HEIGHT`。
- `docs/architecture/gui.md`、`docs/architecture/bodies.md`：写明这条规则。
- 验证：单测覆盖各单位、函数和媒体特性；在 Chrome 里让 iframe 的高度跟着内容走，迭代 200 次，改之前每轮涨
  32 px 或在两个高度之间来回跳，改之后不变。

# 丢弃邮件里相对视口高度的 CSS，修复正文消失与选中卡顿

- 日期：2026-12-22
- 类型：修复

## 背景

打开部分 HTML 邮件（例如 Gmail 的引用回复）后，选择文字变得很慢，几秒后正文消失。系统日志显示 WebContent 进程
内存涨到 20 多 GB 后被 WebKit 因内存超限杀掉。诊断发现这些邮件的内联样式含 `min-height:100vh`：读信区的
web view 高度按页面报告的内容高度设置，而页面里元素的 `100vh` 又等于 web view 的高度，页面高度和 web view
高度形成正反馈，不断把页面撑高并占满内存。

## 决策

- 在 `catmail-html` 的 CSS 清洗里丢弃声明值使用相对视口高度单位的声明（`vh`、`svh`、`lvh`、`dvh`、`vb`、
  `vmin`、`vmax`、`cqh`、`cqb`、`cqmin`、`cqmax`，包括 `calc()` 内部）；宽度单位 `vw` 等不影响页面高度，保留。
  这样所有样式表、内联 `style` 和自定义属性里的这类声明都不会进入页面。
- 不需要改数据库或重拉正文：`serve_images` 每次打开邮件都会重新清洗已存的 HTML，旧版本已清洗过的
  `min-height:100vh` 也会在渲染前被去掉。

## 方案

- `crates/catmail-html/src/css.rs`：`depends_on_viewport_height` 标记相关 Dimension token，`Declarations::parse`
  跳过带该标记的声明；补充单测覆盖所有高度单位、`calc()` 与保留宽度单位。
- `crates/catmail-html/src/images.rs`：新增测试确认旧存储 HTML 经 `serve_images` 重新清洗后去掉 `100vh`。
- `docs/architecture/gui.md`：更新“压制邮件自带的高度与定位”中“暂不处理”的说明。

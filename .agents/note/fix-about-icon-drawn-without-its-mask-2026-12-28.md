# About 里的应用图标没有按 mask 画

- 日期：2026-12-28
- 类型：修复

## 背景

打开设置 › About 时，日志里出现一行警告：

```
WARN nsh_core::svg::drawing: svg: a mask is not drawn; what it masks is drawn whole
```

应用图标里，信封的折线在猫爪周围留了一圈空隙，这圈空隙是用 SVG 的 `<mask>` 做的。About 用 nsh 的 `svg` 元素显示图标，
它把 SVG 转成矢量绘图指令来画，不支持 mask：折线被整条画出来，一直顶到猫爪上，同时打出上面的警告。
从 About 加进来（2026-12-03）起就是这样，和 nsh 的版本无关。

## 决策

- About 改用 `image` 元素显示图标。`image` 让 nsh 用 resvg 把 SVG 栅格化成位图，resvg 支持 mask，
  托盘图标和 Windows 的 `.ico` 走的也是这条路。图标是固定 64 × 64 的一张图，不需要跟主题变色，用不上 `svg` 元素的矢量绘制。
- 没有改图标本身（把折线拆成两段、去掉 mask）：四个图标文件和托盘角标都用 mask，别的渲染路径都画得对，没必要为一个显示位置改素材。

## 方案

- `windows/settings/about.rs`：`svg(..)` 换成 `image(..)`，加 `test_id("about-icon")`。
- 测试：`tests/settings.rs` 的 `about_shows_the_app_icon_as_an_image`，检查这个视图是图片而不是 canvas（没有修复时失败）。

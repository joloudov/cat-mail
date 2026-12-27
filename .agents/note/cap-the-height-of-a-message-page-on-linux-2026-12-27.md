# Cap the height of a message's page on Linux

- Date: 2026-12-27
- Type: fix

## Background

Opening a very long message broke the reading pane until the app was restarted: the body
showed a sliver or nothing, and every message opened afterwards kept the old picture
under its own header. To reproduce: on a screen at scale 2, open a plain-text message of
some 160 KB (about forty screens), then select another message.

The body's web view doesn't scroll; it is as tall as its page. WebKitGTK draws the whole
view into one GPU buffer, and none is taller than the texture limit (16384 device pixels
on common hardware). Given a taller view it logs `Failed to create GBM buffer`, and from
then on it presents no frame, whatever page it is given and however small it becomes
again. Pages still load and report their height, which is why the header changed and the
log said "the page didn't say it painted; shown anyway".

Checked outside the app with the same WebKitGTK in a headless compositor (GL renderer,
scale 2), a web view inside a scrolled window: 8000 points tall draws, and so does a short
page after it; 8200 points fails, and a short page after it in a 200 point view is not
drawn either.

## Decisions

- **The web view is at most 16000 device pixels tall, and a longer page is cut there**,
  with a line below it saying so and a button for "Open in browser". Such messages are
  rare, so the cost is kept small. Rejected for now: letting those pages scroll inside the
  web view (the whole message readable in the app, but a second way of scrolling, with
  focus, the wheel and sideways scrolling to get right).
- **The limit is in device pixels and converted with the screen's scale**, rounded up:
  GTK draws at a whole scale. A margin below 16384 is left.
- **Linux only.** `WKWebView` and WebView2 draw in tiles; cutting pages there would take
  something away for nothing.
- **The composer's quote has the same cap, without the line**: the quote is there to be
  sent, reading it whole is for the reader.

## Implementation

- `crates/catmail-frontend/src/html/page.rs`: `height_limit`, `view_height`, with tests.
- `crates/catmail-gui/src/web/mod.rs`: `TALLEST_BUFFER` for each OS, `web::view_height`.
- `crates/catmail-gui/src/mailbox/reader/`: the web view's height and the "painted"
  check use the capped height; `cut_short` in `view.rs`; `reader.cut_short` in the four
  locales.
- `crates/catmail-gui/src/windows/composer/quote.rs`: the capped height.
- `docs/architecture/gui.md`: the reader section.
- The headless GUI tests have no web view, so the cut page was checked by hand in the
  app: the long message shows up to the cut with the line below it, "Open in browser"
  shows all of it, and the next message opened draws as usual.

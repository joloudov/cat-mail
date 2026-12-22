//! UI layout for the reading pane: command toolbar, message header, WebView body, and attachments.

use catmail_core::{Attachment, MessageSummary};
use catmail_frontend::format;
use catmail_frontend::mailbox::commands::MessageCommand;
use catmail_frontend::mailbox::list::{self as rows, RowId};
use catmail_frontend::mailbox::reader::{self, Header};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::buttons::{Size, busy_note, icon_button, menu_button, separator, text_button};
use crate::clock::clock;
use crate::icons::{Icon, icon};
use crate::mailbox::commands;
use crate::mailbox::compose;
use crate::mailbox::list::back_button;
use crate::mailbox::list::{self};
use crate::mailbox::listing;
use crate::mailbox::rules;
use crate::shell::i18n;
use crate::shell::theme::SelectableText as _;
use crate::{shell::chrome, web};
use catmail_frontend::mailbox::rules as model;

use super::{
    BodyHeight, Reading, Retry, ShowDetails, State, drag_moved, drag_pressed, drag_released,
    open_in_browser, page_painted, page_state, preview_attachment, save_all_attachments,
    save_attachment, show_remote_images,
};
use crate::shell::Window;

/// Builds the persistent reading pane view (kept mounted so its WebView stays warm while
/// drafts or the outbox cover it, and showing an empty prompt when no message is selected).
pub fn reader(w: Window) -> View {
    let state = computed(move || w.local::<Reading>().with(|r| r.state.clone()));
    let failed_ = computed(move || match state.get() {
        State::Failed(error) => Some(error),
        _ => None,
    });
    let empty = move || matches!(state.get(), State::Empty);
    view()
        .flex_1()
        .min_w(px(0.0))
        .on_mouse_move(move |event: &MouseEvent| drag_moved(w, event))
        .on_mouse_up(move |_: &MouseEvent| drag_released(w))
        .child(when(move || !empty(), move || toolbar(w)))
        .child(dynamic(move || match failed_.get() {
            Some(error) => failed(w, error).into_element(),
            None => view().into_element(),
        }))
        .child(
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        // Test ID distinguishes the reader surface from the matching row in the message list.
                        .test_id("reader")
                        .style_when(move || failed_.with(Option::is_some), |s| s.hidden())
                        .accessibility_elements_hidden(empty)
                        .child(message(w)),
                )
                .child(when(empty, empty_state)),
        )
}

/// Centered prompt shown while no message, draft, or outbox entry is selected.
fn empty_state() -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .bg(move || theme().background)
        .items_center()
        .justify_center()
        .p(px(24.0))
        .test_id("reader-empty")
        .child(
            text(|| i18n::t("reader.no_message_selected"))
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
}

fn failed(w: Window, error: String) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(12.0))
        .p(px(16.0))
        .child(
            text(move || i18n::tf("error.open_message", &[("error", &error)]))
                .text_sm()
                .selectable_text()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .h(px(32.0))
                .px(px(14.0))
                .rounded(px(16.0))
                .justify_center()
                .bg(move || theme().secondary)
                .on_press(move || {
                    // Clear `id` before bumping `Retry` so `follow_selection` restarts the load cleanly.
                    w.local::<Reading>().update(|r| r.id = None);
                    w.local::<Retry>().update(|r| r.0 += 1);
                })
                .child(
                    text(|| i18n::t("common.try_again"))
                        .text_sm()
                        .text_color(move || theme().secondary_foreground),
                ),
        )
}

/// Builds the reading pane toolbar with place, mark, content, reply/forward, and rule action groups.
fn toolbar(w: Window) -> impl IntoElement {
    // Share one selected-message memo and command applicability memo across all toolbar buttons.
    // Place and mark commands apply to the whole conversation when it has several messages.
    let message = computed(move || listing::selected_message(w));
    let thread = computed(move || listing::thread_messages(w));
    let selected = move || thread.get();
    let applies = computed(move || commands::applies(w, &selected()));
    let can_edit_labels = move || {
        message.with(|m| {
            m.as_ref()
                .is_some_and(move |m| commands::can_edit_labels(w, m))
        })
    };
    let offered = move || {
        w.local::<Reading>()
            .with(|r| r.remote.offered().filter(|_| r.state == State::Open))
    };
    let has_html = move || w.local::<Reading>().with(|r| r.html.is_some());
    let has_sender = move || message.with(|m| m.as_ref().is_some_and(|m| !m.from.is_empty()));
    let pinned = move || message.with(|m| m.as_ref().is_some_and(|m| m.pinned));
    chrome::toolbar()
        .gap(px(2.0))
        .child(back_button(w))
        .child(separator(Size::Bar))
        .child(commands::group(
            w,
            &MessageCommand::PLACE,
            selected,
            applies,
            Size::Bar,
        ))
        .child(when(can_edit_labels, move || {
            view().flex_row().child(icon_button(
                || Icon::Tag,
                i18n::key("command.labels"),
                || true,
                Size::Bar,
                move || commands::edit_labels(w),
            ))
        }))
        .child(icon_button(
            move || {
                if pinned() {
                    Icon::BookmarkSolid
                } else {
                    Icon::Bookmark
                }
            },
            move || {
                i18n::t(if pinned() {
                    "command.unpin"
                } else {
                    "command.pin"
                })
            },
            move || message.with(|m| m.is_some()),
            Size::Bar,
            move || {
                if let Some(current) = listing::selected_message(w) {
                    commands::toggle_pin(w, &current);
                }
            },
        ))
        .child(separator(Size::Bar))
        .child(commands::group(
            w,
            &MessageCommand::MARKS,
            selected,
            applies,
            Size::Bar,
        ))
        .child(separator(Size::Bar))
        .child(web::remote_images_button(offered, Size::Bar, move || {
            show_remote_images(w)
        }))
        .child(icon_button(
            || Icon::ArrowTopRightOnSquare,
            i18n::key("command.open_in_browser"),
            has_html,
            Size::Bar,
            move || open_in_browser(w),
        ))
        .child(separator(Size::Bar))
        .child(icon_button(
            || Icon::ArrowUturnLeft,
            i18n::key("command.reply"),
            || true,
            Size::Bar,
            move || compose::reply(w, false),
        ))
        .child(when(
            move || w.local::<Reading>().with(|r| r.can_reply_all),
            move || {
                icon_button(
                    || Icon::ArrowUturnLeftDouble,
                    i18n::key("command.reply_all"),
                    || true,
                    Size::Bar,
                    move || compose::reply(w, true),
                )
            },
        ))
        .child(icon_button(
            || Icon::ArrowUturnRight,
            i18n::key("command.forward"),
            || true,
            Size::Bar,
            move || compose::forward(w, false),
        ))
        .child(menu_button(
            Icon::ChevronDown,
            i18n::key("command.more_ways_to_forward"),
            Size::Bar,
            move || compose::choose_forward(w),
        ))
        .child(separator(Size::Bar))
        .child(icon_button(
            || Icon::Funnel,
            i18n::key("command.filter_like"),
            has_sender,
            Size::Bar,
            move || rules::filter_like_selected(w),
        ))
        .child(icon_button(
            || Icon::BLOCKED,
            i18n::key("command.block_sender"),
            has_sender,
            Size::Bar,
            move || rules::block_selected_sender(w),
        ))
}

/// Banner shown above the body when the sender is blocked, offering an Unblock button (leaving the message in place).
fn blocked_sender(w: Window, entries: Memo<Vec<String>>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .pl(px(12.0))
        .pr(px(6.0))
        .py(px(4.0))
        .rounded(px(10.0))
        .bg(move || theme().muted)
        .child(icon(|| Icon::BLOCKED, 16.0).text_color(move || theme().muted_foreground))
        .child(
            text(move || i18n::text(&entries.with(|e| model::blocked_line(e))))
                .flex_1()
                .text_sm()
                .text_color(move || theme().foreground),
        )
        .child(text_button(
            i18n::key("rule.block.unblock"),
            false,
            move || crate::windows::rules::unblock(w, entries.get_untracked()),
        ))
}

/// Navigates the reader to message `id` in the conversation, expanding its thread row
/// in the list first when grouping hides it.
fn open_thread_message(w: Window, id: catmail_core::MessageId) {
    crate::mailbox::listing::open(w, RowId::Message(id));
}

/// Builds the conversation header: message count, position, and previous/next buttons.
fn thread_navigation(
    w: Window,
    thread: Memo<Vec<MessageSummary>>,
    position: Memo<(usize, usize)>,
) -> impl IntoElement {
    let ids = computed(move || {
        let list = thread.get();
        let (index, len) = position.get();
        (
            index.checked_sub(1).and_then(|i| list.get(i)).map(|m| m.id),
            (index + 1 < len)
                .then(|| list.get(index + 1).map(|m| m.id))
                .flatten(),
        )
    });
    let older_id = move || ids.get().0;
    let newer_id = move || ids.get().1;
    let count = move || thread.with(Vec::len);
    let index = move || position.get().0;
    let len = move || position.get().1;
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .test_id("thread-navigation")
        .child(
            text(move || {
                i18n::tf(
                    "reader.thread.position",
                    &[("index", &(index() + 1)), ("count", &len().max(count()))],
                )
            })
            .text_xs()
            .text_color(move || theme().muted_foreground),
        )
        .child(view().flex_1())
        .child(icon_button(
            || Icon::ArrowLeft,
            i18n::key("reader.thread.previous"),
            move || older_id().is_some(),
            Size::Row,
            move || {
                if let Some(id) = older_id() {
                    open_thread_message(w, id);
                }
            },
        ))
        .child(icon_button(
            || Icon::ArrowRight,
            i18n::key("reader.thread.next"),
            move || newer_id().is_some(),
            Size::Row,
            move || {
                if let Some(id) = newer_id() {
                    open_thread_message(w, id);
                }
            },
        ))
}

/// Renders collapsed conversation messages as clickable cards that open that message.
fn collapsed_messages(w: Window, messages: Memo<Vec<MessageSummary>>) -> impl IntoElement {
    view().gap(px(6.0)).child(each(
        move || messages.get(),
        |m| m.id,
        move |message, _| {
            let sender = move || message.with(|m| format::sender(&m.from).to_owned());
            let subject =
                move || message.with(|m| i18n::text(&format::subject(m.subject.as_deref())));
            let date = move || {
                message.with(|m| {
                    format::date(m.date, &clock(w))
                        .map(|d| i18n::text(&d))
                        .unwrap_or_default()
                })
            };
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().muted)
                .hover(|s| s.bg(move || theme().accent))
                .test_id("thread-collapsed")
                .label(move || {
                    i18n::tf(
                        "reader.thread.open_message",
                        &[("sender", &sender()), ("subject", &subject())],
                    )
                })
                .on_press(move || open_thread_message(w, message.get_untracked().id))
                .child(
                    text(move || rows::initial(&sender()))
                        .w(px(22.0))
                        .h(px(22.0))
                        .flex_shrink_0()
                        .rounded(px(11.0))
                        .justify_center()
                        .bg(move || {
                            list::avatar_color(&message.with(|m| {
                                m.from.first().map(|a| a.email.clone()).unwrap_or_default()
                            }))
                        })
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(sender)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .flex_shrink_0()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(subject)
                        .text_sm()
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(date)
                        .text_xs()
                        .flex_shrink_0()
                        .text_color(move || theme().muted_foreground),
                )
        },
    ))
}

/// Renders the scrollable message content: subject, labels, sender header, body WebView, and attachments.
fn message(w: Window) -> impl IntoElement {
    let reading = w.local::<Reading>();
    let header = computed(move || reading.with(|r| r.header.clone()));
    let field = move |f: fn(&Header) -> String| move || header.with(f);
    let thread = computed(move || listing::thread_messages(w));
    let position = computed(move || {
        let current = listing::selected_id(w);
        let len = thread.with(Vec::len);
        let index = thread.with(|list| {
            current
                .and_then(|id| list.iter().position(|m| m.id == id))
                .unwrap_or(0)
        });
        (index, len)
    });
    let other = computed(move || {
        let (index, len) = position.get();
        let current = listing::selected_id(w);
        thread.with(|list| {
            let mut older = Vec::new();
            let mut newer = Vec::new();
            if list.len() > 1 {
                for (ix, message) in list.iter().enumerate() {
                    if Some(message.id) == current {
                        continue;
                    }
                    if ix < index {
                        older.push(message.clone());
                    } else {
                        newer.push(message.clone());
                    }
                }
            }
            let _ = len;
            (older, newer)
        })
    });
    let older = computed(move || other.with(|(older, _)| older.clone()));
    let newer = computed(move || other.with(|(_, newer)| newer.clone()));
    let labels = computed(move || {
        listing::selected_message(w)
            .map(|m| list::user_label_names(w, &m))
            .unwrap_or_default()
    });
    let details = move || w.local::<ShowDetails>().with(|d| d.0);
    let muted = move || theme().muted_foreground;
    let title = view()
        .gap(px(8.0))
        .child(
            text(move || header.with(|h| i18n::text(&h.subject())))
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .selectable_text()
                .text_color(move || theme().foreground),
        )
        .child(when(
            move || labels.with(|l| !l.is_empty()),
            move || {
                view().flex_row().flex_wrap().gap(px(4.0)).child(each(
                    move || labels.get(),
                    |name| name.clone(),
                    |name, _| {
                        text(move || name.get())
                            .px(px(6.0))
                            .rounded(px(4.0))
                            .text_xs()
                            .bg(move || theme().muted)
                            .text_color(move || theme().muted_foreground)
                    },
                ))
            },
        ));
    let sender = view()
        .flex_row()
        .items_start()
        .gap(px(12.0))
        .child(
            view()
                .w(px(36.0))
                .h(px(36.0))
                .flex_shrink_0()
                .rounded(px(18.0))
                .items_center()
                .justify_center()
                .bg(move || header.with(|h| list::avatar_color(&h.sender_key)))
                .child(
                    text(move || header.with(|h| rows::initial(&h.sender)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            text(field(|h| h.sender.clone()))
                                .font_weight(FontWeight::SEMIBOLD)
                                .selectable_text()
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(field(|h| h.sender_email.clone().unwrap_or_default()))
                                .text_xs()
                                .selectable_text()
                                .text_color(muted),
                        )
                        .child(view().flex_1())
                        .child(
                            text(move || {
                                let clock = clock(w);
                                header.with(|h| {
                                    format::date(h.date, &clock)
                                        .map(|d| i18n::text(&d))
                                        .unwrap_or_default()
                                })
                            })
                            .text_xs()
                            .text_color(muted),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            text(move || header.with(|h| i18n::text(&h.recipients())))
                                .number_of_lines(1)
                                .flex_shrink(1.0)
                                .min_w(px(0.0))
                                .text_xs()
                                .text_color(muted),
                        )
                        .child(
                            view()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .on_press(move || w.local::<ShowDetails>().update(|d| d.0 = !d.0))
                                .child(
                                    text(move || {
                                        i18n::t(if details() {
                                            "reader.hide_details"
                                        } else {
                                            "reader.details"
                                        })
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                                ),
                        ),
                ),
        );
    let full_header = when(details, move || {
        view()
            .gap(px(4.0))
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(move || theme().muted)
            .child(each(
                move || header.with(|h| h.details(&clock(w))),
                |(field, _)| *field,
                move |detail, _| {
                    view()
                        .flex_row()
                        .items_start()
                        .gap(px(8.0))
                        .child(
                            text(move || i18n::t(detail.get().0))
                                .w(px(64.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(muted),
                        )
                        .child(
                            text(move || i18n::text(&detail.get().1))
                                .flex_1()
                                .text_xs()
                                .selectable_text()
                                .text_color(move || theme().foreground),
                        )
                },
            ))
    });
    let blocking = computed(move || rules::blocking_selected(w));
    let blocked = when(
        move || blocking.with(|entries| !entries.is_empty()),
        move || blocked_sender(w, blocking),
    );
    let scroll_ref = element_ref();
    page_state(w).borrow_mut().scroll = Some(scroll_ref);
    let sideways = web::Sideways::new();
    let opacity = |hidden: bool| if hidden { 0.0_f32 } else { 1.0 };
    // Hide the header if no list summary was available while loading.
    let header_shown = move || opacity(reading.with(|r| r.header_hidden));
    // Keep the WebView opaque (using [`body`]'s overlay to hide it) because zero-opacity WebViews may skip painting.
    let shown = move || opacity(reading.with(|r| r.hidden));
    let multi = move || thread.with(Vec::len) > 1;
    let pane = scroll().flex_1().element_ref(&scroll_ref).child(
        view()
            .px(px(24.0))
            .pt(px(20.0))
            .pb(px(32.0))
            .gap(px(16.0))
            .child(when(multi, move || thread_navigation(w, thread, position)))
            .child(when(
                move || multi() && older.with(|o| !o.is_empty()),
                move || collapsed_messages(w, older),
            ))
            .child(
                view()
                    .gap(px(16.0))
                    .opacity(header_shown)
                    .child(title)
                    .child(sender)
                    .child(full_header)
                    .child(blocked),
            )
            .child(body(w, sideways))
            .child(view().opacity(shown).child(attachments(w)))
            .child(when(
                move || multi() && newer.with(|n| !n.is_empty()),
                move || collapsed_messages(w, newer),
            )),
    );
    // Wrap the scroll area so horizontal overflow gets a pane-bottom scrollbar.
    sideways.around(pane)
}

fn body(w: Window, sideways: web::Sideways) -> impl IntoElement {
    let reading = w.local::<Reading>();
    // Reuse the single persistent WebView across messages rather than recreating it.
    let hidden = move || reading.with(|r| r.hidden);
    let loading = move || reading.with(|r| r.state == State::Loading);
    // Extend horizontally into the pane's padding because the HTML page applies its own margins.
    view()
        .mx(px(-16.0))
        .child(web_view(w, sideways))
        // Cover the WebView with an opaque overlay while hidden so WebKit continues painting underneath.
        .child(when(hidden, move || {
            view()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .z_index(1)
                .bg(move || page_background(w))
                .items_center()
                .pt(px(32.0))
                .child(when(loading, loading_message))
        }))
}

/// Renders the loading indicator shown inside the body overlay.
fn loading_message() -> impl IntoElement {
    busy_note(i18n::key("reader.loading"))
}

/// Returns the theme-matched page background color used before WebKit paints.
fn page_background(w: Window) -> AdaptiveColor {
    web::background(w.local::<Reading>().with(|r| r.page_dark))
}

fn web_view(w: Window, sideways: web::Sideways) -> impl IntoElement {
    let reading = w.local::<Reading>();
    // Memoize `page` separately so unrelated `Reading` updates do not clone large HTML strings.
    let page = computed(move || reading.with(|r| r.page.clone()));
    web::web_view(
        w,
        move || page.get(),
        move |height| w.local::<BodyHeight>().set(BodyHeight(height)),
        move |height| page_painted(w, height),
        sideways,
    )
    .bg(move || page_background(w))
    .h(move || px(w.local::<BodyHeight>().with(|h| h.0).max(web::MIN_HEIGHT)))
}

/// Renders the attachment chips below the message body.
fn attachments(w: Window) -> impl IntoElement {
    let attachments = move || w.local::<Reading>().with(|r| r.attachments.clone());
    when(
        move || w.local::<Reading>().with(|r| !r.attachments.is_empty()),
        move || {
            view()
                .gap(px(8.0))
                .pt(px(16.0))
                .border_t_1()
                .border_color(move || theme().border)
                .child(when(
                    move || w.local::<Reading>().with(|r| r.attachments.len() > 1),
                    move || {
                        view()
                            .flex_row()
                            .items_center()
                            .child(
                                text(move || {
                                    i18n::tf(
                                        "reader.attachments_count",
                                        &[("count", &attachments().len())],
                                    )
                                })
                                .flex_1()
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                            )
                            .child(text_button(
                                i18n::key("reader.save_all"),
                                false,
                                move || save_all_attachments(w),
                            ))
                    },
                ))
                .child(view().flex_row().flex_wrap().gap(px(8.0)).child(each(
                    attachments,
                    |a| a.id,
                    move |attachment, _| attachment_chip(w, attachment),
                )))
        },
    )
}

fn attachment_chip(w: Window, attachment: ReadSignal<Attachment>) -> impl IntoElement {
    let image = move || attachment.with(|a| a.mime_type.starts_with("image/"));
    let names = computed(move || {
        attachment.with(|a| {
            let (name, label) = reader::attachment_label(a);
            (i18n::text(&name), i18n::text(&label))
        })
    });
    view()
        .flex_row()
        .items_center()
        .h(px(30.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(move || theme().border)
        .hover(|s| s.bg(move || theme().accent))
        .test_id("attachment-chip")
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .h_full()
                .pl(px(10.0))
                .pr(px(4.0))
                .on_press(move || preview_attachment(w, attachment.get_untracked()))
                .on_press_down(move |event: &PressEvent| {
                    drag_pressed(w, attachment.get_untracked(), event)
                })
                .tooltip(crate::buttons::tooltip(move || {
                    names.with(|(name, _)| {
                        i18n::tf("reader.preview_attachment_tooltip", &[("name", name)])
                    })
                }))
                .test_id("attachment-preview")
                .child(
                    icon(
                        move || if image() { Icon::Photo } else { Icon::Document },
                        16.0,
                    )
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(move || names.with(|(_, label)| label.clone()))
                        .text_sm()
                        .text_color(move || theme().foreground),
                ),
        )
        .child(crate::buttons::icon_button(
            || Icon::ArrowDownTray,
            move || names.with(|(name, _)| i18n::tf("reader.save_attachment", &[("name", name)])),
            || true,
            Size::Row,
            move || save_attachment(w, attachment.get_untracked()),
        ))
}

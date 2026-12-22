//! Middle pane displaying the message list or search results, grouped by day.
//!
//! - Data fetching, paging, and selection state live in `listing.rs` (backed by
//!   `catmail_frontend::mailbox::list`).
//! - Row rendering (favicon circle, three text lines, trailing date/time, checkboxes) lives in
//!   `rows.rs`; `favicons.rs` lazy-loads sender favicons into a per-window cache.

mod favicons;
mod rows;

use catmail_core::FlagFilter;
use catmail_frontend::composer::ComposeFrom;
use catmail_frontend::mailbox::commands::MessageCommand;
use catmail_frontend::mailbox::list::{self, Listing, RowId};
use catmail_frontend::mailbox::{self, Source};
use nsh_base::theme;
use nsh_core::element::desktop::MenuItem;
use nsh_core::element::{ElementRef, input};
use nsh_core::geometry::Percentage;
use nsh_core::prelude::*;

use crate::accounts::{self, Accounts, with_accounts};
use crate::buttons::{Size, icon_button};
use crate::clock;
use crate::engine::client;
use crate::form;
use crate::icons::{Icon, icon};
use crate::mailbox::commands;
use crate::mailbox::folder_commands;
use crate::mailbox::listing::{
    Checked, ListRef, Loading, SearchText, Selected, SelectedPlace, checked_messages, clear_search,
    filter, keyed, load_more, settle, toggle_checked, typed,
};
use crate::mailbox::rules;
use crate::shell::Window;
use crate::shell::chrome;
use crate::shell::i18n;

use favicons::favicon;
use rows::{Rows, item};
pub use rows::{avatar_color, user_label_names};

/// Overrides the favicon service endpoint in tests; `None` disables favicon fetches.
#[cfg(test)]
pub(crate) fn set_favicon_endpoint(endpoint: Option<String>) {
    favicons::set_test_endpoint(endpoint);
}

/// Row most recently selected, marked with [`AnchorRef`] so [`reveal_selection`] can check whether it is mounted.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Anchored(pub(super) Option<RowId>);

#[derive(Clone, Default)]
pub(super) struct AnchorRef(pub(super) Option<ElementRef>);

#[derive(Clone, Default)]
struct SearchRef(Option<ElementRef>);

pub fn focus_search(w: Window) {
    if let Some(search) = w.local::<SearchRef>().with_untracked(|r| r.0) {
        search.focus();
    }
}

/// Leading toolbar back button that clears selection and closes an overlay pane.
pub fn back_button(w: Window) -> View {
    icon_button(
        || Icon::ArrowLeft,
        i18n::key("common.back"),
        || true,
        Size::Bar,
        move || w.local::<Selected>().set(Selected(None)),
    )
}

/// Opens the selected draft in a composer window (triggered by Enter or double-click).
fn edit_selected_draft(w: Window) {
    if let Some(RowId::Draft(id)) = w.local::<Selected>().with_untracked(|s| s.0) {
        super::compose::open(w, ComposeFrom::Draft(id));
    }
}

/// Pre-connects searchable IMAP accounts on search focus (`MailClient::connect_for_search`) so the first query does not wait on login.
fn connect_ahead(w: Window) {
    w.spawn(async {
        if let Err(e) = client().connect_for_search(None).await {
            tracing::warn!(error = %e, "couldn't connect ahead of a search");
        }
    });
}

/// Clears the search input, restores the selected place immediately without debounce, and returns keyboard focus to the list.
fn clear_search_field(w: Window, search: ElementRef) {
    settle(w, clear_search(w), "");
    search.blur();
}

/// Binds message action shortcuts operating on checked messages, or the selected message.
fn bind_command_keys(w: Window) {
    let keys = [
        ("e", MessageCommand::Archive),
        ("delete", MessageCommand::Delete),
        ("backspace", MessageCommand::Delete),
        ("mod+shift+m", MessageCommand::Move),
        ("mod+shift+u", MessageCommand::ToggleRead),
        ("mod+shift+l", MessageCommand::ToggleFlag),
    ];
    for (key, command) in keys {
        on_key(key, move |_| commands::run(w, command, keyed(w)));
    }
    // Match Gmail's shortcut for editing labels.
    on_key("l", move |_| commands::edit_labels(w));
}

/// Toggles the checkbox on the selected message (matching Gmail's `x` shortcut).
fn toggle_selected(w: Window) {
    if let Some(RowId::Message(id)) = w.local::<Selected>().with_untracked(|s| s.0) {
        toggle_checked(w, id);
    }
}

pub fn list_column(w: Window) -> impl IntoElement {
    let list_ref = element_ref();
    w.local::<ListRef>().set(ListRef(Some(list_ref)));
    form::keys_without_dialog(w, move || {
        on_key("x", move |_| toggle_selected(w));
        on_key("enter", move |_| edit_selected_draft(w));
        bind_command_keys(w);
    });
    follow_the_calendar(w);
    reveal_selection(w, list_ref);
    view().flex_1().min_w(px(0.0)).child(header(w)).child(
        list(move || w.local::<Listing>().with(Listing::len), {
            let rows = Rows::new(w);
            move |at| item(rows, at)
        })
        .content_padding_x(px(12.0))
        .keys(move || w.local::<Listing>().with(Listing::keys))
        .on_load_more(move || load_more(w))
        .empty(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .child(
                    text(move || {
                        // Keep the empty placeholder blank while the initial fetch is loading.
                        if w.local::<Loading>().get().0 {
                            String::new()
                        } else {
                            i18n::text(
                                &w.local::<Listing>()
                                    .with(|l| list::empty_text(l.source(), l.filter())),
                            )
                        }
                    })
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .estimated_item_size(px(72.0))
        .element_ref(&list_ref)
        .test_id("list")
        .flex_1(),
    )
}

/// Scrolls a newly selected row into view when it is too far down to be mounted (such as a
/// notification target), leaving visible rows exactly where they are.
fn reveal_selection(w: Window, list: ElementRef) {
    let anchor = element_ref();
    w.local::<AnchorRef>().set(AnchorRef(Some(anchor)));
    let last_selected = stored(None::<RowId>);
    effect(move || {
        let selected = w.local::<Selected>().with(|s| s.0);
        if last_selected.replace(selected) == selected {
            return;
        }
        let Some(row) = selected else {
            return;
        };
        let Some(ix) = w.local::<Listing>().with_untracked(|l| l.line_of(row)) else {
            return;
        };
        w.local::<Anchored>().set(Anchored(Some(row)));
        w.spawn(async move {
            next_frame().await;
            if anchor.measure().await.is_some() {
                return;
            }
            if w.local::<Listing>().with_untracked(|l| l.line_of(row)) != Some(ix)
                || w.local::<Selected>().with_untracked(|s| s.0) != Some(row)
            {
                return;
            }
            list.scroll_to_index(ix as u32, Percentage(0.5), px(0.0), false);
        });
    });
}

/// Regroups list items by day whenever the local timezone or calendar date changes.
fn follow_the_calendar(w: Window) {
    effect(move || {
        let calendar = clock::calendar(w);
        if !w
            .local::<Listing>()
            .with_untracked(|l| l.grouped_by(&calendar))
        {
            w.local::<Listing>().update(|l| l.regroup(&calendar));
        }
    });
}

fn sync_button(w: Window) -> impl IntoElement {
    // Derive a boolean memo so account refreshes do not restart the spinner animation.
    let syncing = computed(move || accounts::syncing(w));
    crate::buttons::busy_icon_button(
        || Icon::ArrowPath,
        move || {
            i18n::t(if syncing.get() {
                "list.syncing"
            } else {
                "list.sync_now"
            })
            .to_owned()
        },
        move || accounts::has_accounts(w),
        move || syncing.get(),
        Size::Bar,
        move || accounts::sync(w),
    )
}

fn header(w: Window) -> impl IntoElement {
    let title = computed(move || {
        let source = w.local::<Listing>().with(|l| l.source().cloned());
        let place = w.local::<SelectedPlace>().with(|p| p.0.clone());
        w.local::<crate::windows::settings::Prefs>().with(|p| {
            w.local::<Accounts>().with(|a| {
                let accounts = a.list();
                (
                    mailbox::list_title(source.as_ref(), place.clone(), accounts, &p.0.sidebar),
                    mailbox::list_note(source.as_ref(), place, accounts, &p.0.sidebar),
                )
            })
        })
    });
    let lists_messages = move || {
        w.local::<Listing>()
            .with(|l| l.source().is_some_and(Source::lists_messages))
    };
    let search = element_ref();
    w.local::<SearchRef>().set(SearchRef(Some(search)));
    view()
        .px(px(12.0))
        .pb(px(8.0))
        .gap(px(4.0))
        .child(
            // Match the adjacent toolbar height and serve as the window drag area on macOS.
            chrome::move_row()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(sync_button(w))
                .child(message_view_button(w))
                .child(empty_trash_button(w))
                .child(search_field(w, search)),
        )
        .child(
            // Reserve fixed bar height so swapping the note for bulk-command buttons does not shift rows, aligned with the sync icon and day headers.
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .h(px(Size::Bar.box_size()))
                .pl(px(8.0))
                .pr(px(4.0))
                .child(when(lists_messages, move || check_all(w)))
                .child(
                    text(move || title.with(|t| i18n::text(&t.0)))
                        .number_of_lines(1)
                        .flex_shrink(1.0)
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(dynamic(move || {
                    // Replace the count/status note with bulk action buttons when rows are checked.
                    if has_checked(w) {
                        commands::buttons(w, move || checked_messages(w), Size::Bar).into_element()
                    } else {
                        text(move || {
                            title.with(|t| t.1.as_ref().map(i18n::text).unwrap_or_default())
                        })
                        .text_xs()
                        .text_color(move || theme().muted_foreground)
                        .into_element()
                    }
                })),
        )
}

/// Builds the top-bar button that switches between single messages and conversation
/// grouping, updating the persisted setting.
fn message_view_button(w: Window) -> impl IntoElement {
    let grouped = computed(move || {
        w.local::<crate::windows::settings::Prefs>()
            .with(|p| p.0.group_conversations)
    });
    let label = move || {
        i18n::t(if grouped.get() {
            "list.view.single"
        } else {
            "list.view.grouped"
        })
    };
    view()
        .w(px(30.0))
        .h(px(30.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .items_center()
        .justify_center()
        .bg(move || {
            if grouped.get() {
                crate::shell::theme::tint(theme().primary)
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .hover(|s| s.bg(move || theme().accent))
        .label(label)
        .tooltip(crate::buttons::tooltip(label))
        .test_id("list-view-toggle")
        .on_press(move || {
            crate::shell::update_settings(|s| s.group_conversations = !s.group_conversations);
        })
        .child(
            icon(
                move || {
                    if grouped.get() {
                        Icon::ChatBubbleLeftRightSolid
                    } else {
                        Icon::ChatBubbleLeftRight
                    }
                },
                18.0,
            )
            .text_color(move || theme().foreground),
        )
}

/// Builds the toolbar button that empties the Trash folder currently shown, enabled only there
/// while it still lists messages.
fn empty_trash_button(w: Window) -> impl IntoElement {
    let enabled = computed(move || {
        let Some(place) = w.local::<SelectedPlace>().with(|p| p.0.clone()) else {
            return false;
        };
        if !folder_commands::is_trash_place(w, &place) {
            return false;
        }
        let sidebar = w
            .local::<crate::windows::settings::Prefs>()
            .with(|p| p.0.sidebar.clone());
        let source = with_accounts(w, |accounts| place.source(accounts, &sidebar));
        w.local::<Listing>().with(|listing| {
            listing.source() == Some(&source) && listing.messages().next().is_some()
        })
    });
    icon_button(
        || Icon::Trash,
        i18n::key("folder.menu.empty_trash"),
        move || enabled.get(),
        Size::Bar,
        move || {
            if let Some(place) = w.local::<SelectedPlace>().with_untracked(|p| p.0.clone()) {
                folder_commands::empty_trash(w, place);
            }
        },
    )
    .disabled(move || !enabled.get())
    .test_id("empty-trash")
}

/// Builds the pill-shaped search input matching the adjacent Compose button.
fn search_field(w: Window, search: ElementRef) -> impl IntoElement {
    view()
        .flex_1()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .h(px(36.0))
        .px(px(12.0))
        .rounded(px(18.0))
        .border_1()
        .border_color(move || theme().input)
        .child(icon(|| Icon::MagnifyingGlass, 16.0).text_color(move || theme().muted_foreground))
        .child(
            input()
                .value(move || w.local::<SearchText>().with(|t| t.0.clone()))
                .label(|| i18n::t("list.search"))
                .placeholder(|| i18n::t("list.search"))
                .on_change(move |text: &str| typed(w, text.to_owned()))
                .on_focus(move || connect_ahead(w))
                .element_ref(&search)
                .flex_1()
                .text_sm()
                .text_color(move || theme().foreground),
        )
        // Show the clear button only when the search input is non-empty (matching AppKit).
        .child(when(
            move || w.local::<SearchText>().with(|t| !t.0.is_empty()),
            move || {
                view()
                    .flex_shrink_0()
                    .mr(px(-4.0))
                    .p(px(2.0))
                    .rounded(px(10.0))
                    .text_color(move || theme().muted_foreground)
                    .hover(|s| s.text_color(move || theme().foreground))
                    .label(|| i18n::t("list.clear_search"))
                    .on_press(move || clear_search_field(w, search))
                    .child(icon(|| Icon::XCircleSolid, 16.0))
            },
        ))
}

fn has_checked(w: Window) -> bool {
    w.local::<Checked>().with(|c| !c.0.is_empty())
}

/// Builds the select-all checkbox and the flag-filter menu beside it.
fn check_all(w: Window) -> impl IntoElement {
    let counts = computed(move || {
        let listed = w.local::<Listing>().with(|l| l.visible_messages().count());
        let checked = w.local::<Checked>().with(|c| c.0.len());
        (listed, checked)
    });
    let all = move || counts.with(|&(listed, checked)| checked > 0 && checked == listed);
    let shown = computed(move || w.local::<Listing>().with(Listing::filter));
    let filtered = move || shown.get() != FlagFilter::All;
    view()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(
            view()
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .rounded(px(4.0))
                .border_1()
                .items_center()
                .justify_center()
                .border_color(move || {
                    if all() {
                        theme().primary
                    } else {
                        theme().input
                    }
                })
                .bg(move || {
                    if all() {
                        theme().primary
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .label(|| i18n::t("list.select_all"))
                .on_press(move || {
                    if all() {
                        w.local::<Checked>().set(Checked::default());
                    } else {
                        // Select all currently loaded messages matching the active filter.
                        let listed = w
                            .local::<Listing>()
                            .with_untracked(|l| l.visible_messages().map(|m| m.id).collect());
                        w.local::<Checked>().set(Checked(listed));
                    }
                })
                .child(when(all, || {
                    icon(|| Icon::Check, 12.0).text_color(move || theme().primary_foreground)
                })),
        )
        .child(
            // Funnel button: filled with an active filter label when filtering.
            view()
                .flex_row()
                .items_center()
                .flex_shrink_0()
                .gap(px(4.0))
                .h(px(24.0))
                .px(px(4.0))
                .rounded(px(6.0))
                .hover(|s| s.bg(move || theme().accent))
                .label(|| i18n::t("list.filter"))
                .tooltip(crate::buttons::tooltip(|| i18n::t("list.filter")))
                .on_press(move || {
                    let current = shown.get_untracked();
                    let filters = list::FILTERS.into_iter().map(|which| {
                        MenuItem::new(i18n::text_now(&list::filter_label(which)))
                            .checked(which == current)
                            .on_select(move || {
                                if which != current {
                                    filter(w, which);
                                }
                            })
                    });
                    // Offer to turn an active search query into an incoming mail rule.
                    let searching = w
                        .local::<Listing>()
                        .with_untracked(|l| matches!(l.source(), Some(Source::Search(_))));
                    let rule = [
                        MenuItem::separator(),
                        MenuItem::new(i18n::t_now("list.rule_from_search"))
                            .on_select(move || rules::from_search(w)),
                    ];
                    let items = filters
                        .chain(rule.into_iter().filter(|_| searching))
                        .collect();
                    w.open_menu(items);
                })
                .child(
                    icon(
                        move || {
                            if filtered() {
                                Icon::FunnelSolid
                            } else {
                                Icon::Funnel
                            }
                        },
                        15.0,
                    )
                    .text_color(move || {
                        if filtered() {
                            theme().primary
                        } else {
                            theme().muted_foreground
                        }
                    }),
                )
                .child(when(filtered, move || {
                    text(move || i18n::text(&list::filter_label(shown.get())))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary)
                })),
        )
}

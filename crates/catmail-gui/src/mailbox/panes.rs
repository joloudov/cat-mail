//! Permanent three-pane horizontal mailbox layout:
//! - Left: resizable sidebar (`sidebar`)
//! - Middle: resizable message list (`list`)
//! - Right: always-present detail pane for messages (`reader`), with drafts (`draft`) or
//!   outbox entries (`outbox`) overlaid while selected

use catmail_frontend::mailbox::list::RowId;
use catmail_frontend::settings::layout::{
    LIST_WIDTHS, PaneWidths as SavedPaneWidths, SIDEBAR_WIDTHS,
};
use nsh_base::{HandleEdge, resize_handle, theme};
use nsh_core::prelude::*;

use super::{draft, outbox, reader};
use crate::mailbox::list;
use crate::mailbox::listing::Selected;
use crate::mailbox::picker::picker;
use crate::mailbox::sidebar;
use crate::shell::{self, Window};

/// Detail panes that cover the reader instead of replacing it.
#[derive(Clone, Copy, PartialEq)]
enum Pane {
    Draft,
    Outbox,
}

/// User-adjusted sidebar and list widths for this window.
#[derive(Clone, Copy, PartialEq)]
struct PaneWidths {
    sidebar: f32,
    list: f32,
}

impl Default for PaneWidths {
    fn default() -> Self {
        Self::from(shell::settings().panes.clamped())
    }
}

impl From<SavedPaneWidths> for PaneWidths {
    fn from(saved: SavedPaneWidths) -> Self {
        Self {
            sidebar: saved.sidebar,
            list: saved.list,
        }
    }
}

impl From<PaneWidths> for SavedPaneWidths {
    fn from(widths: PaneWidths) -> Self {
        Self {
            sidebar: widths.sidebar,
            list: widths.list,
        }
    }
}

/// Builds a trailing-edge resize handle that updates `field` within `range`, anchoring each drag to the initial width so interrupted drags stay clean.
fn edge_handle(
    w: Window,
    field: fn(&mut PaneWidths) -> &mut f32,
    range: (f32, f32),
    test_id: &'static str,
) -> impl IntoElement {
    let widths = w.local::<PaneWidths>();
    let from = stored(0.0_f32);
    resize_handle()
        .edge(HandleEdge::Trailing)
        // Show a pill grip on hover that lengthens and darkens while actively dragged.
        .thumb_class(
            "h-5 w-[3px] rounded-full bg-muted-foreground opacity-0 \
             group-hover:opacity-35 group-active:h-11 group-active:opacity-90 transition",
        )
        // A pointer-transparent marker gives tests a stable selector for the band.
        .child(
            view()
                .test_id(test_id)
                .w(px(1.0))
                .h_full()
                .pointer_events(PointerEvents::None),
        )
        .on_drag_start(move || {
            from.replace(*field(&mut widths.get_untracked()));
        })
        .on_drag_move(move |by: &Points| {
            let mut next = widths.get();
            *field(&mut next) = (from.get() + by.0).clamp(range.0, range.1);
            // `set` ignores equal values so clamping at a bound avoids extra restyles.
            widths.set(next);
        })
        .on_drag_end(move |_by: &Points| {
            let saved = SavedPaneWidths::from(widths.get_untracked());
            if shell::settings().panes != saved {
                shell::update_settings(|settings| settings.panes = saved);
            }
        })
}

pub fn panes(w: Window) -> impl IntoElement {
    // Track only the overlay variant so switching between messages does not rebuild the reader.
    let overlay = computed(move || {
        w.local::<Selected>().with(|s| {
            s.0.and_then(|row| match row {
                RowId::Draft(_) => Some(Pane::Draft),
                RowId::Outbox(_) => Some(Pane::Outbox),
                RowId::Message(_) => None,
            })
        })
    });
    let widths = w.local::<PaneWidths>();
    // Split into separate memos so dragging one divider does not restyle the other pane.
    let sidebar_width = computed(move || widths.with(|w| w.sidebar));
    let list_width = computed(move || widths.with(|w| w.list));
    let sidebar_width = move || sidebar_width.get();
    let list_width = move || list_width.get();
    view()
        .flex_1()
        .flex_row()
        .child(
            view()
                .relative()
                .test_id("sidebar-pane")
                .w(move || px(sidebar_width()))
                .flex_shrink_0()
                .border_r_1()
                .border_color(move || theme().border)
                .child(sidebar::sidebar(w))
                .child(edge_handle(
                    w,
                    |w| &mut w.sidebar,
                    SIDEBAR_WIDTHS,
                    "sidebar-resize",
                )),
        )
        .child(
            view()
                .relative()
                .test_id("list-pane")
                .w(move || px(list_width()))
                .flex_shrink_0()
                .bg(move || theme().background)
                .border_r_1()
                .border_color(move || theme().border)
                .child(list::list_column(w))
                .child(edge_handle(w, |w| &mut w.list, LIST_WIDTHS, "list-resize")),
        )
        .child(
            // Keep the reader mounted so its WebKit process stays warm while drafts or outbox
            // entries cover it; overlays draw above the reader only while such a row is selected.
            view()
                .relative()
                .test_id("reader-pane")
                .flex_1()
                .min_w(px(0.0))
                .bg(move || theme().background)
                .child(reader::reader(w))
                .child(when(
                    move || overlay.get().is_some(),
                    move || {
                        view()
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .bottom(px(0.0))
                            .bg(move || theme().background)
                            .child(dynamic(move || match overlay.get() {
                                Some(Pane::Draft) => draft::pane(w).into_element(),
                                Some(Pane::Outbox) => outbox::pane(w).into_element(),
                                None => view().into_element(),
                            }))
                    },
                )),
        )
        .child(picker(w))
}

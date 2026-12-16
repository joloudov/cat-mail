//! Ordering an account's rules in Settings › Rules by dragging a row onto another: it
//! takes the place before that row when dropped on its upper half, after it on the lower.
//!
//! Where a drop puts the rule is `catmail_frontend::mailbox::rules::dropped`, asked of the
//! window's rules as they are then; the move itself is `MailClient::move_rule`, as the
//! row's menu makes it.

use catmail_core::RuleId;
use catmail_frontend::mailbox::rules;
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_core::{DragEvent, DragValue};

use crate::engine::client;
use crate::icons::{Icon, icon};
use crate::shell::Window;
use crate::windows::rules::{Rules, attempt};

/// The value of a drag: the rule whose row it started on.
struct Dragged(RuleId);

/// Where the rule being dragged would go if dropped now: beside which rule's row, and
/// whether after it.
#[derive(Clone, Copy, Default, PartialEq)]
struct Gap(Option<(RuleId, bool)>);

/// Makes the row of the rule `id`, titled `title`, one that is dragged to reorder its
/// account's rules and one the others are dropped on.
pub fn orderable(row: View, w: Window, id: RuleId, title: String) -> View {
    let gap = w.local::<Gap>();
    let leave = move || {
        if gap.with_untracked(|g| g.0.is_some_and(|(at, _)| at == id)) {
            gap.set(Gap(None));
        }
    };
    let line = move |after: bool| {
        when(
            move || gap.with(|g| g.0 == Some((id, after))),
            move || insertion_line(after),
        )
    };
    row.drag_value(move || DragValue::new(Dragged(id)))
        .drag_preview(preview(title))
        // Any other rule of the account: one of its two halves moves the dragged one.
        .can_drop(move |value: &DragValue| {
            [false, true]
                .iter()
                .any(|&after| place(w, value, id, after).is_some())
        })
        .on_drag_over(move |over: &DragEvent| {
            let after = lower_half(over);
            let to = place(w, &over.value, id, after);
            gap.set(Gap(to.map(|_| (id, after))));
        })
        .on_drag_leave(move |_: &DragEvent| leave())
        .on_drop(move |drop: &DragEvent| {
            leave();
            let (dragged, to) = match place(w, &drop.value, id, lower_half(drop)) {
                Some(place) => place,
                None => return,
            };
            let change = async move { client().move_rule(dragged, to).await };
            attempt(w, "error.change_rule", change);
        })
        .child(line(false))
        .child(line(true))
}

/// Whether the pointer is in the lower half of the row it is over.
fn lower_half(event: &DragEvent) -> bool {
    event.position.y.0 >= event.size.height.0 / 2.0
}

/// The rule `value` carries and the index it takes when dropped before or `after` the rule
/// `onto`; `None` when that moves nothing.
fn place(w: Window, value: &DragValue, onto: RuleId, after: bool) -> Option<(RuleId, usize)> {
    let dragged = value.downcast_ref::<Dragged>()?.0;
    let to = w
        .local::<Rules>()
        .with_untracked(|r| rules::dropped(&r.0, dragged, onto, after))?;
    Some((dragged, to))
}

/// The line across a row's top or bottom edge that shows where the rule would go.
fn insertion_line(after: bool) -> View {
    let line = view()
        .test_id("rule-gap")
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .h(px(2.0))
        .rounded(px(1.0))
        .bg(move || theme().primary);
    match after {
        true => line.bottom(px(-1.0)),
        false => line.top(px(-1.0)),
    }
}

/// What follows the pointer: the rule's title.
fn preview(title: String) -> impl IntoElement {
    // Below and beside the pointer, so the cursor doesn't cover it.
    view().pl(px(12.0)).pt(px(12.0)).child(
        view()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .h(px(28.0))
            .max_w(px(280.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(move || theme().border)
            .bg(move || theme().popover)
            .shadow_lg()
            .child(icon(|| Icon::Funnel, 14.0).text_color(move || theme().muted_foreground))
            .child(
                text(title)
                    .number_of_lines(1)
                    .text_sm()
                    .text_color(move || theme().popover_foreground),
            ),
    )
}

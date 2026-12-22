//! Shared motion tokens and layout transitions. Every transition resolves immediately when
//! reduced motion is enabled.

use nsh_base::{CollapsibleElement, collapsible};
use nsh_core::element::{LayoutAnimation, LayoutCurve, LayoutTransition};
use nsh_core::prelude::*;

use crate::icons::{Icon, icon};

/// Standard transition duration for sliding rows and rotating chevrons.
const BASE_MS: f32 = 240.0;
/// Exit duration, faster than entrance.
const FAST_MS: f32 = 180.0;

/// Layout animation that fades in added elements and eases updated elements between frames.
const GLIDE: LayoutAnimation = LayoutAnimation {
    create: Some(LayoutTransition::new(LayoutCurve::EaseOut, BASE_MS)),
    update: Some(LayoutTransition::new(LayoutCurve::EaseInEaseOut, BASE_MS)),
    delete: None,
};

/// Animates list row additions, removals, and reorderings in the current commit unless
/// reduced motion is enabled.
pub fn glide_rows() {
    if reduce_motion() {
        return;
    }
    animate_layout(LayoutAnimation {
        delete: Some(LayoutTransition::new(LayoutCurve::EaseIn, FAST_MS)),
        ..GLIDE
    });
}

/// Builds a collapsible container that animates its clipped height open and closed.
pub fn fold(open: impl Fn() -> bool + 'static) -> CollapsibleElement {
    collapsible().open(open).reveal(true)
}

/// Renders a chevron that points right when `open` is false and rotates downward when true.
pub fn chevron(open: impl Fn() -> bool + 'static, size: f32) -> Svg {
    icon(|| Icon::ChevronRight, size)
        .rotate(move || deg(if open() { 90.0 } else { 0.0 }))
        .transition_transform()
        .duration(BASE_MS)
        .ease_in_out()
}

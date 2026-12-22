//! Headless tests for the permanent three-pane layout and persisted geometry.

use nsh_core::geometry::{Points, Size, point};
use nsh_testing::DragOptions;

use super::{TestMail, WAIT, wait_until};
use crate::shell;

fn width(app: &mut nsh_testing::Headless, selector: &str) -> f32 {
    app.screen()
        .layout(selector)
        .unwrap()
        .unwrap()
        .bounds
        .size
        .width
        .0
}

#[test]
fn drags_persist_pane_and_window_geometry_for_the_next_window() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();

    app.drag(
        "id:sidebar-resize",
        point(Points(60.0), Points(0.0)),
        DragOptions::default(),
    )
    .unwrap();
    wait_until("the sidebar width is saved", || {
        shell::settings().panes.sidebar == 300.0
    });
    assert_eq!(width(app, "id:sidebar-pane"), 300.0);

    app.drag(
        "id:list-resize",
        point(Points(80.0), Points(0.0)),
        DragOptions::default(),
    )
    .unwrap();
    wait_until("the list width is saved", || {
        shell::settings().panes.list == 448.0
    });
    assert_eq!(width(app, "id:list-pane"), 448.0);

    // Resizing the window saves its placement once the new bounds settle.
    app.set_viewport(Size::new(Points(1100.0), Points(720.0)))
        .unwrap();
    wait_until("the window placement is saved", || {
        shell::settings().window_placement.is_some_and(|placement| {
            placement.is_valid()
                && placement.bounds.size.width == 1100.0
                && placement.bounds.size.height == 720.0
        })
    });
    let saved = shell::settings().window_placement.unwrap();

    // Closing the main window keeps the app resident; reopening uses the saved layout.
    desktop.close(&main);
    desktop.wait_closed(&main);
    shell::show_at(None);
    let reopened = desktop.window(shell::APP_NAME);
    desktop
        .app
        .wait_for_within(&reopened.at("Weekend plans"), WAIT)
        .unwrap();
    let app = &mut desktop.app;
    assert_eq!(width(app, "id:sidebar-pane"), 300.0);
    assert_eq!(width(app, "id:list-pane"), 448.0);
    let state = app.window_state("main").unwrap().unwrap();
    assert_eq!(state.placement.bounds.origin.x.0, saved.bounds.origin.x);
    assert_eq!(state.placement.bounds.origin.y.0, saved.bounds.origin.y);
    assert_eq!(state.placement.bounds.size.width.0, saved.bounds.size.width);
    assert_eq!(
        state.placement.bounds.size.height.0,
        saved.bounds.size.height
    );
}

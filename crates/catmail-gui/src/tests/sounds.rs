//! Headless tests for mail action sounds and the Settings › General toggle.

use std::time::{Duration, Instant};

use nsh_testing::Headless;

use super::{TestMail, WAIT, compose, open_message, wait_until};
use crate::shell;
use crate::shell::headless::Desktop;

fn play_sources(app: &Headless) -> Vec<String> {
    app.audio_calls()
        .into_iter()
        .filter(|call| call.command == "play")
        .map(|call| call.src)
        .collect()
}

/// Starts the background mail hooks production wires at engine open; headless tests return
/// from `Launch` with an already-open engine, so they do not reach that callback.
fn start_hooks() {
    shell::in_app(|| {
        crate::system::sound::start();
        crate::system::new_mail::start();
    });
}

/// Waits for `done`, pumping nsh's headless event loop while doing so.
fn wait_for(desktop: &mut Desktop, what: &str, mut done: impl FnMut(&Headless) -> bool) {
    let until = Instant::now() + WAIT;
    loop {
        if done(&desktop.app) {
            return;
        }
        assert!(Instant::now() < until, "timed out waiting for {what}");
        desktop.app.wait(Duration::from_millis(20)).unwrap();
    }
}

fn loaded_sounds(desktop: &mut Desktop) -> Vec<String> {
    start_hooks();
    wait_for(desktop, "the four sounds to load", |app| {
        app.audio_calls()
            .iter()
            .filter(|call| call.command == "load")
            .count()
            == 4
    });
    desktop
        .app
        .audio_calls()
        .into_iter()
        .filter(|call| call.command == "load")
        .map(|call| call.src)
        .collect()
}

#[test]
fn mail_actions_play_their_distinct_sounds() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();
    let loaded = loaded_sounds(&mut desktop);
    assert_eq!(loaded.len(), 4);
    assert!(
        loaded
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            == 4,
        "loaded sounds share a source: {loaded:?}"
    );
    assert!(play_sources(&desktop.app).is_empty(), "opening is silent");

    // Arrival: message lands in INBOX and remains unread through the gather window.
    mail.imap.state().inbox().append(
        b"From: Bob <bob@example.com>\r\nTo: alice@example.com\r\nSubject: Fresh arrival\r\n\
          Date: Sat, 17 Oct 2026 10:00:00 +0800\r\nMessage-ID: <fresh@example.com>\r\n\
          \r\nJust arrived.\r\n",
        &[],
    );
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    wait_for(&mut desktop, "the arrival sound", |app| {
        play_sources(app).len() == 1
    });
    assert_eq!(play_sources(&desktop.app)[0], loaded[0]);

    // Sent: content is queued/sent successfully.
    let composer = compose(&mut desktop, &main);
    desktop
        .app
        .type_text(&composer.at("label:To"), "bob@example.com")
        .unwrap();
    desktop
        .app
        .type_text(&composer.at("label:Subject"), "Sound check")
        .unwrap();
    desktop
        .app
        .type_text(&composer.at("label:Message"), "Hello.")
        .unwrap();
    desktop.app.press(&composer.at("Send")).unwrap();
    desktop.wait_closed(&composer);
    wait_for(&mut desktop, "the sent sound", |app| {
        play_sources(app).len() == 2
    });
    assert_eq!(play_sources(&desktop.app)[1], loaded[1]);
    wait_until("the message is delivered", || !mail.delivered().is_empty());

    // Archived and deleted each play their own cue after the change succeeds.
    open_message(&mut desktop.app, "Quarterly report");
    desktop.app.press("label:Archive").unwrap();
    desktop.app.wait_for_gone("Quarterly report", WAIT).unwrap();
    wait_for(&mut desktop, "the archive sound", |app| {
        play_sources(app).len() == 3
    });
    assert_eq!(play_sources(&desktop.app)[2], loaded[2]);

    open_message(&mut desktop.app, "Weekend plans");
    desktop.app.press("label:Delete").unwrap();
    desktop.app.wait_for_gone("Weekend plans", WAIT).unwrap();
    wait_for(&mut desktop, "the delete sound", |app| {
        play_sources(app).len() == 4
    });
    assert_eq!(play_sources(&desktop.app)[3], loaded[3]);
}

#[test]
fn turning_off_play_sounds_silences_mail_actions() {
    let mail = TestMail::start();
    let (mut desktop, _main) = mail.open();
    desktop.app.wait_for("3 unread").unwrap();
    loaded_sounds(&mut desktop);
    assert!(shell::settings().play_sounds);

    let app = &mut desktop.app;
    app.press_key("mod+,").unwrap();
    app.wait_for_within("id:settings", WAIT).unwrap();
    app.press("Play sounds").unwrap();
    wait_until("the sound setting is off", || {
        !shell::settings().play_sounds
    });
    app.press("Close").unwrap();
    app.wait_for_gone("id:settings", WAIT).unwrap();

    open_message(app, "Weekend plans");
    app.press("label:Delete").unwrap();
    app.wait_for_gone("Weekend plans", WAIT).unwrap();
    wait_until("the message reached Trash", || {
        mail.on_server("Trash") == ["Weekend plans"]
    });
    desktop.app.wait(Duration::from_millis(100)).unwrap();
    assert!(
        play_sources(&desktop.app).is_empty(),
        "a sound played with Play sounds off"
    );
}

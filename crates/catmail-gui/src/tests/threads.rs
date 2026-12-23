//! Headless tests for grouping messages by conversation and its setting/header toggle.

use super::{TestMail, WAIT, wait_until};
use crate::shell;

fn raw(subject: &str, message_id: &str, references: &str, time: &str) -> String {
    format!(
        "From: Bob <bob@example.com>\r\nTo: alice@example.com\r\nSubject: {subject}\r\n\
         Date: {time} +0800\r\nMessage-ID: <{message_id}>\r\n\
         In-Reply-To: <{references}>\r\nReferences: <{references}>\r\n\
         \r\nBody of {subject}.\r\n"
    )
}

#[test]
fn conversation_grouping_collapses_and_expands_threads_from_the_header_toggle() {
    let root = raw(
        "Root subject",
        "root@example.com",
        "root@example.com",
        "Sat, 17 Oct 2026 10:00:00",
    );
    let reply = raw(
        "Reply subject",
        "reply@example.com",
        "root@example.com",
        "Sat, 17 Oct 2026 10:05:00",
    );
    let mail = TestMail::start_with_messages(&[&root, &reply]);
    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for_within(&main.at("Reply subject"), WAIT)
        .unwrap();
    app.wait_for_within(&main.at("Root subject"), WAIT).unwrap();
    assert!(!shell::settings().group_conversations);

    // The header icon turns on conversation grouping.
    app.press("id:list-view-toggle").unwrap();
    wait_until("conversation grouping is on", || {
        shell::settings().group_conversations
    });
    app.wait_for_within("id:thread-toggle", WAIT).unwrap();
    app.wait_for_gone(&main.at("Root subject"), WAIT).unwrap();
    assert!(app.screen().count("id:thread-toggle").unwrap() >= 1);

    // Expanding shows the older message; collapsing hides it again.
    app.press("id:thread-toggle").unwrap();
    app.wait_for_within(&main.at("Root subject"), WAIT).unwrap();
    app.press("id:thread-toggle").unwrap();
    app.wait_for_gone(&main.at("Root subject"), WAIT).unwrap();

    // Settings › Reading offers the same switch and updates the list.
    app.press_key("mod+,").unwrap();
    app.wait_for_within("id:settings", WAIT).unwrap();
    app.press("Reading").unwrap();
    app.wait_for_within("label:Single messages", WAIT).unwrap();
    app.press("label:Single messages").unwrap();
    wait_until("conversation grouping is off", || {
        !shell::settings().group_conversations
    });
    app.press("Close").unwrap();
    app.wait_for_gone("id:settings", WAIT).unwrap();
    app.wait_for_within(&main.at("Root subject"), WAIT).unwrap();
    app.wait_for_within(&main.at("Reply subject"), WAIT)
        .unwrap();
}

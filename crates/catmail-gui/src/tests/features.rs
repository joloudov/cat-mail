//! Headless tests for send undo/later, templates, recipient autocomplete, threaded reading,
//! smart folders, pinned messages, and attachment chips.

use catmail_core::{Flags, ListQuery};

use super::{TestMail, WAIT, compose, open_message, wait_until};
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
fn undo_send_restores_the_draft_before_delivery() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    let composer = compose(&mut desktop, &main);
    desktop
        .app
        .type_text(&composer.at("label:To"), "bob@example.com")
        .unwrap();
    desktop
        .app
        .type_text(&composer.at("label:Subject"), "Undo me")
        .unwrap();
    desktop
        .app
        .type_text(&composer.at("label:Message"), "Still writing")
        .unwrap();
    desktop.app.press(&composer.at("Send")).unwrap();
    desktop.wait_closed(&composer);

    let app = &mut desktop.app;
    app.wait_for_within("Undo", WAIT).unwrap();
    app.press("Undo").unwrap();
    let again = desktop.window("Undo me");
    let app = &mut desktop.app;
    app.wait_for_within(&again.at("label:Subject"), WAIT)
        .unwrap();
    assert_eq!(
        app.screen().input_text(&again.at("label:Subject")).unwrap(),
        Some("Undo me")
    );
    assert_eq!(
        app.screen().input_text(&again.at("label:To")).unwrap(),
        Some("bob@example.com")
    );
    assert!(mail.delivered().is_empty(), "the sent copy was withdrawn");
}

#[test]
fn send_later_queues_a_scheduled_entry() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    let composer = compose(&mut desktop, &main);
    let app = &mut desktop.app;
    app.type_text(&composer.at("label:To"), "bob@example.com")
        .unwrap();
    app.type_text(&composer.at("label:Subject"), "Later")
        .unwrap();
    app.press(&composer.at("label:Send later")).unwrap();
    app.choose_menu_item("In 1 hour").unwrap();
    desktop.wait_closed(&composer);

    wait_until("the message is scheduled in the outbox", || {
        pollster::block_on(mail.client.list_outbox(None))
            .unwrap()
            .iter()
            .any(|entry| entry.scheduled_at.is_some())
    });
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let entries = pollster::block_on(mail.client.list_outbox(None)).unwrap();
    assert!(
        entries[0].scheduled_at.is_some_and(|at| at > now + 3000),
        "{entries:?}"
    );
    assert!(mail.delivered().is_empty());
    let app = &mut desktop.app;
    assert!(
        app.screen()
            .texts()
            .join("\n")
            .contains("Message scheduled"),
        "{:?}",
        app.screen().texts()
    );
}

#[test]
fn templates_are_managed_in_settings_and_inserted_in_the_composer() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    {
        let app = &mut desktop.app;
        app.press_key("mod+,").unwrap();
        app.wait_for_within("id:settings", WAIT).unwrap();
        app.press("Templates").unwrap();
        app.wait_for_within("Add template", WAIT).unwrap();
        app.press("Add template").unwrap();
        app.wait_for_within("label:Name", WAIT).unwrap();
        app.type_text("label:Name", "Invoice").unwrap();
        app.type_text("label:Default subject", "Your invoice")
            .unwrap();
        app.type_text("label:Message text", "Hello from template")
            .unwrap();
        app.press("Save").unwrap();
        app.wait_for_gone("label:Name", WAIT).unwrap();
        wait_until("the template is saved", || {
            shell::settings()
                .templates
                .iter()
                .any(|t| t.name == "Invoice" && t.subject == "Your invoice")
        });
        assert!(app.screen().shows("Invoice"));
        app.press("Close").unwrap();
        app.wait_for_gone("id:settings", WAIT).unwrap();
    }

    let composer = compose(&mut desktop, &main);
    let app = &mut desktop.app;
    app.press(&composer.at("label:Templates")).unwrap();
    app.choose_menu_item("Invoice").unwrap();
    app.wait_for_within(&composer.at("label:Subject"), WAIT)
        .unwrap();
    wait_until("the template subject is applied", || {
        app.screen()
            .input_text(&composer.at("label:Subject"))
            .unwrap()
            == Some("Your invoice")
    });
    app.wait_for_within(&composer.at("text:Hello from template"), WAIT)
        .unwrap();
}

#[test]
fn recipient_autocomplete_suggests_local_contacts() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    let composer = compose(&mut desktop, &main);
    let app = &mut desktop.app;
    app.type_text(&composer.at("label:To"), "bo").unwrap();
    app.wait_for_within("id:recipient-suggestions >> text:bob@example.com", WAIT)
        .unwrap();
    app.press("id:recipient-suggestions >> text:bob@example.com")
        .unwrap();
    app.wait_for_gone("id:recipient-suggestions", WAIT).unwrap();
    assert_eq!(
        app.screen().input_text(&composer.at("label:To")).unwrap(),
        Some("Bob <bob@example.com>")
    );
}

#[test]
fn thread_reader_shows_collapsed_messages_and_navigates() {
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
    open_message(app, "Reply subject");
    app.wait_for_within("id:reader >> text:Message 2 of 2", WAIT)
        .unwrap();
    app.wait_for_within("id:reader >> id:thread-collapsed", WAIT)
        .unwrap();
    assert!(
        app.screen()
            .texts()
            .iter()
            .any(|t| t.contains("Root subject"))
    );

    app.press("id:reader >> id:thread-collapsed").unwrap();
    app.wait_for_within("id:reader >> text:Message 1 of 2", WAIT)
        .unwrap();
    app.press("id:reader >> label:Next message").unwrap();
    app.wait_for_within("id:reader >> text:Message 2 of 2", WAIT)
        .unwrap();

    app.wait_for_within(&main.at("label:Mark as unread"), WAIT)
        .unwrap();
    app.press(&main.at("label:Mark as unread")).unwrap();
    let account = mail.account.expect("an account");
    let thread_flags = || {
        let messages = pollster::block_on(
            mail.client
                .list_inboxes(Some(vec![account]), ListQuery::new(100)),
        )
        .unwrap();
        messages
            .into_iter()
            .filter(|m| {
                m.subject.as_deref() == Some("Root subject")
                    || m.subject.as_deref() == Some("Reply subject")
            })
            .map(|m| m.flags)
            .collect::<Vec<_>>()
    };
    wait_until("every message in the thread is unread", || {
        let flags = thread_flags();
        flags.len() == 2 && flags.iter().all(|f| !f.contains(Flags::SEEN))
    });
    app.wait_for_within(&main.at("label:Mark as read"), WAIT)
        .unwrap();
    app.press(&main.at("label:Mark as read")).unwrap();
    wait_until("every message in the thread is read", || {
        let flags = thread_flags();
        flags.len() == 2 && flags.iter().all(|f| f.contains(Flags::SEEN))
    });
}

#[test]
fn smart_folders_filter_and_pinned_messages_have_the_pin_folder() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    {
        let app = &mut desktop.app;
        app.press_key("mod+,").unwrap();
        app.wait_for_within("id:settings", WAIT).unwrap();
        app.press("Smart folders").unwrap();
        app.wait_for_within("Add smart folder", WAIT).unwrap();
        app.press("Add smart folder").unwrap();
        app.wait_for_within("label:Name", WAIT).unwrap();
        app.type_text("label:Name", "Reports").unwrap();
        app.type_text("label:Search text", "report").unwrap();
        app.press("Save").unwrap();
        app.wait_for_gone("label:Name", WAIT).unwrap();
        wait_until("the smart folder is saved", || {
            shell::settings()
                .sidebar
                .smart_folders
                .iter()
                .any(|f| f.name == "Reports")
        });
        app.press("Close").unwrap();
        app.wait_for_gone("id:settings", WAIT).unwrap();
    }
    let app = &mut desktop.app;
    app.wait_for_within("id:sidebar-scroll >> text:Reports", WAIT)
        .unwrap();
    app.press("id:sidebar-scroll >> text:Reports").unwrap();
    app.wait_for_within("Quarterly report", WAIT).unwrap();
    assert!(!app.screen().shows("Lunch on Friday"));

    app.press("id:sidebar-scroll >> text:Inbox >> nth=0")
        .unwrap();
    app.wait_for_within("Lunch on Friday", WAIT).unwrap();
    open_message(app, "Lunch on Friday");
    app.press(&main.at("label:Pin")).unwrap();
    wait_until("the message is pinned", || {
        pollster::block_on(mail.client.list_pinned(None, ListQuery::new(100)))
            .unwrap()
            .len()
            == 1
    });
    app.press("id:sidebar-scroll >> text:Pin").unwrap();
    app.wait_for_within("Lunch on Friday", WAIT).unwrap();

    open_message(app, "Lunch on Friday");
    app.press(&main.at("label:Unpin")).unwrap();
    app.wait_for_gone("Lunch on Friday", WAIT).unwrap();
    app.wait_for_within("No pinned messages", WAIT).unwrap();
}

#[test]
fn attachment_chips_preview_and_offer_save_all() {
    let raw = "From: Bob <bob@example.com>\r\nTo: alice@example.com\r\nSubject: Two files\r\n\
        Date: Sat, 17 Oct 2026 11:00:00 +0800\r\nMessage-ID: <files@example.com>\r\n\
        Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
        --b\r\nContent-Type: text/plain\r\n\r\nSee attached.\r\n\
        --b\r\nContent-Type: text/plain; name=\"note.txt\"\r\n\
        Content-Disposition: attachment; filename=\"note.txt\"\r\n\r\nhello\r\n\
        --b\r\nContent-Type: application/pdf; name=\"invoice.pdf\"\r\n\
        Content-Disposition: attachment; filename=\"invoice.pdf\"\r\n\r\n%PDF-1.4\r\n\
        --b--\r\n";
    let mail = TestMail::start_with_messages(&[raw]);
    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    open_message(app, "Two files");
    app.wait_for_within("id:reader >> id:attachment-chip >> nth=0", WAIT)
        .unwrap();
    wait_until("the attachments are listed", || {
        let texts = app.screen().texts().join("\n");
        texts.contains("note.txt") && texts.contains("invoice.pdf")
    });
    app.wait_for_within("id:reader >> label:Save all", WAIT)
        .unwrap();
    assert!(
        app.screen()
            .matches("id:reader >> id:attachment-preview")
            .unwrap()
    );
}

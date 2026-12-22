//! Headless tests for creating, renaming, deleting, and folding folders in the sidebar.

use catmail_core::{FolderRole, ListQuery};
use catmail_testkit::{FakeMailbox, ServerState};

use super::{QUESTION, TestMail, WAIT, answer, asked, wait_until};
use crate::shell;

#[test]
fn folders_are_made_renamed_and_deleted_from_the_sidebar() {
    let mail = TestMail::start();
    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;

    app.right_click("text:alice@example.com >> nth=0").unwrap();
    app.choose_menu_item("New folder").unwrap();
    app.type_text("label:New folder", "Projects").unwrap();
    app.press("Create").unwrap();
    app.wait_for_gone("label:New folder", WAIT).unwrap();
    app.wait_for_within("Projects", WAIT).unwrap();
    assert!(mail.has_folder("Projects"));

    app.right_click("Projects").unwrap();
    app.choose_menu_item("Rename").unwrap();
    let rename = "label:Rename “Projects”";
    app.clear(rename).unwrap();
    app.type_text(rename, "Clients").unwrap();
    app.submit(rename).unwrap();
    app.wait_for_within("Clients", WAIT).unwrap();
    app.wait_for_gone("Projects", WAIT).unwrap();
    assert!(mail.has_folder("Clients") && !mail.has_folder("Projects"));

    app.right_click("Clients").unwrap();
    app.choose_menu_item("Delete").unwrap();
    // The question is answered first: Settings would open over it.
    app.wait_for_within(QUESTION, WAIT).unwrap();
    app.press_key("mod+,").unwrap();
    assert!(
        !app.screen().shows("Back up"),
        "Settings opened over the question"
    );
    shell::show_settings();
    app.wait(std::time::Duration::from_millis(100)).unwrap();
    assert!(
        !app.screen().shows("Back up"),
        "the Settings command opened over the question"
    );
    answer(app, "Delete");
    app.wait_for_gone("Clients", WAIT).unwrap();
    wait_until("Clients is deleted on the server", || {
        !mail.has_folder("Clients")
    });
}

#[test]
fn accounts_section_folds_with_its_header_arrow_and_remembers_it() {
    let mail = TestMail::start();
    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();
    app.wait_for_within("label:Collapse Accounts", WAIT)
        .unwrap();
    let left = |app: &nsh_testing::Headless, selector: &str| {
        app.screen()
            .layout(selector)
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
            .0
    };
    let header_left = left(app, "id:sidebar-scroll >> text:Accounts");
    assert_eq!(
        left(app, "id:sidebar-scroll >> text:alice@example.com") - header_left,
        12.0
    );

    app.press("label:Collapse Accounts").unwrap();
    app.wait_for_within("label:Expand Accounts", WAIT).unwrap();
    app.wait_for_gone("text:alice@example.com", WAIT).unwrap();
    wait_until("Accounts stays collapsed", || {
        !shell::settings().sidebar.accounts_open
    });

    // The collapsed section is restored when the main window reopens.
    desktop.close(&main);
    desktop.wait_closed(&main);
    shell::show_at(None);
    let reopened = desktop.window(shell::APP_NAME);
    let app = &mut desktop.app;
    app.wait_for_within(&reopened.at("label:Expand Accounts"), WAIT)
        .unwrap();
    assert!(!app.screen().shows("alice@example.com"));
    app.press("label:Expand Accounts").unwrap();
    app.wait_for_within(&reopened.at("text:alice@example.com"), WAIT)
        .unwrap();
    wait_until("Accounts is expanded again", || {
        shell::settings().sidebar.accounts_open
    });
}

#[test]
fn unified_folders_under_all_inboxes_show_and_fold() {
    let mail = TestMail::start();
    let account = mail.account.unwrap();
    let projects =
        pollster::block_on(mail.client.create_folder(account, None, "Projects")).unwrap();
    assert_eq!(projects.name, "Projects");
    mail.imap
        .state()
        .mailbox_mut("Projects")
        .append_simple("Alice plan");
    pollster::block_on(mail.client.sync_account(account)).unwrap();

    let mut bob = ServerState::new("bob", "pw");
    let mut bob_projects = FakeMailbox::new("Projects");
    bob_projects.append_simple("Bob plan");
    bob.mailboxes.push(bob_projects);
    bob.inbox().append_simple("Bob inbox");
    let (_bob_server, _bob_account) = mail.add_account(bob);

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;

    // All Inboxes starts expanded with unified folders; account sections stay collapsed.
    app.wait_for_within("Projects", WAIT).unwrap();
    app.wait_for_within("Trash", WAIT).unwrap();
    app.wait_for_within("id:sidebar-scroll >> text:Inbox", WAIT)
        .unwrap();
    app.wait_for_within("label:Expand alice@example.com", WAIT)
        .unwrap();
    app.wait_for_within("label:Expand bob@example.com", WAIT)
        .unwrap();
    app.wait_for_within("id:sidebar-scroll >> text:Drafts", WAIT)
        .unwrap();

    // The unified folder lists matching folders of both accounts.
    app.press("Projects").unwrap();
    app.wait_for_within("Alice plan", WAIT).unwrap();
    app.wait_for_within("Bob plan", WAIT).unwrap();

    // Collapsing All Inboxes hides its unified folders; expanding restores them.
    app.press("label:Collapse All Inboxes").unwrap();
    app.wait_for_within("label:Expand All Inboxes", WAIT)
        .unwrap();
    app.wait_for_gone("Trash", WAIT).unwrap();
    app.press("label:Expand All Inboxes").unwrap();
    app.wait_for_within("Trash", WAIT).unwrap();
    app.wait_for_within("Projects", WAIT).unwrap();
}

#[test]
fn a_folder_menu_closes_when_its_folder_is_deleted() {
    let mail = TestMail::start();
    let account = mail.account.unwrap();
    let folder = pollster::block_on(mail.client.create_folder(account, None, "Projects")).unwrap();
    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for_within("Projects", WAIT).unwrap();
    app.right_click("Projects").unwrap();
    assert!(app.menu().is_some());
    // A refresh that keeps the folder leaves its menu open.
    pollster::block_on(mail.client.create_folder(account, None, "Clients")).unwrap();
    app.wait_for_within("Clients", WAIT).unwrap();
    assert!(app.menu().is_some(), "a refresh closed the menu");
    pollster::block_on(mail.client.delete_folder(folder.id)).unwrap();
    app.wait_for_gone("Projects", WAIT).unwrap();
    assert!(
        app.menu().is_none(),
        "the menu of a deleted folder stayed open"
    );
}

#[test]
fn accounts_and_folders_fold_and_unfold() {
    let mail = TestMail::start();
    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    let new_folder = |app: &mut nsh_testing::Headless, on: &str, label: &str, name: &str| {
        app.right_click(on).unwrap();
        app.choose_menu_item("New folder").unwrap();
        app.type_text(label, name).unwrap();
        app.press("Create").unwrap();
        app.wait_for_gone(label, WAIT).unwrap();
        app.wait_for_within(name, WAIT).unwrap();
    };
    new_folder(
        app,
        "text:alice@example.com >> nth=0",
        "label:New folder",
        "Projects",
    );
    new_folder(app, "Projects", "label:New folder in “Projects”", "2026");

    app.press("label:Collapse Projects").unwrap();
    app.wait_for_gone("2026", WAIT).unwrap();
    app.press("label:Expand Projects").unwrap();
    app.wait_for_within("2026", WAIT).unwrap();

    // Collapsing an account hides its folders and subfolders, and expanding restores their prior state.
    app.press("text:alice@example.com >> nth=0").unwrap();
    app.wait_for_gone("Projects", WAIT).unwrap();
    app.wait_for_gone("2026", WAIT).unwrap();
    app.press("text:alice@example.com >> nth=0").unwrap();
    app.wait_for_within("Projects", WAIT).unwrap();
    app.wait_for_within("2026", WAIT).unwrap();

    // Double-clicking a folder row toggles its expansion in addition to selecting it.
    app.press("Projects").unwrap();
    app.press("Projects").unwrap();
    app.wait_for_gone("2026", WAIT).unwrap();
    app.press("label:Expand Projects").unwrap();
    app.wait_for_within("2026", WAIT).unwrap();

    // Clicking the account chevron toggles folding while keeping the selected folder open in the list.
    app.press("label:Collapse alice@example.com").unwrap();
    app.wait_for_within("label:Expand alice@example.com", WAIT)
        .unwrap();
    app.wait_for_gone("2026", WAIT).unwrap();
    app.press("label:Expand alice@example.com").unwrap();
    app.wait_for_within("2026", WAIT).unwrap();
}

/// Verifies that the sidebar status note element is omitted when there is no connection note.
#[test]
fn the_sidebar_has_no_empty_note() {
    let mail = TestMail::start();
    let (desktop, _main) = mail.open();
    assert_eq!(desktop.app.screen().count("id:sidebar-note"), Ok(0));
}

#[test]
fn unread_counts_stay_visible_for_all_folder_rows() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap
        .state()
        .mailbox_mut("Trash")
        .append_simple("Unread in Trash");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();
    // Inbox shows 3 unread and Trash shows 1 without selecting or hovering either count.
    wait_until("Inbox and Trash counters stay visible", || {
        app.screen()
            .count("id:sidebar-scroll >> id:item-count")
            .unwrap()
            == 2
    });
    app.wait_for_within("id:sidebar-scroll >> text:1", WAIT)
        .unwrap();
}

#[test]
fn toolbar_empty_trash_activates_only_in_non_empty_trash() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap
        .state()
        .mailbox_mut("Trash")
        .append_simple("Old trash");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    let trash = pollster::block_on(mail.client.list_folders(account))
        .unwrap()
        .into_iter()
        .find(|folder| folder.role == Some(FolderRole::Trash))
        .expect("the Trash folder");

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    let disabled = |app: &mut nsh_testing::Headless| {
        app.screen()
            .accessibility_state("id:empty-trash")
            .unwrap()
            .disabled
    };
    app.wait_for("3 unread").unwrap();
    // The toolbar icon is visible but disabled outside Trash.
    assert!(disabled(app));

    // A Trash folder with messages enables it; emptying the folder disables it again.
    app.press("Trash").unwrap();
    app.wait_for_within("Old trash", WAIT).unwrap();
    wait_until("Empty Trash enables in a non-empty Trash", || {
        !disabled(app)
    });
    app.press("id:empty-trash").unwrap();
    let question = asked(app);
    assert!(question.contains("Empty Trash"), "{question}");
    answer(app, "Empty Trash");
    wait_until("the server Trash is empty", || {
        mail.on_server("Trash").is_empty()
    });
    wait_until("local Trash is empty", || {
        pollster::block_on(mail.client.list_messages(trash.id, ListQuery::new(100)))
            .unwrap()
            .is_empty()
    });
    wait_until("Empty Trash disables itself once Trash is empty", || {
        disabled(app)
    });

    // Back in a folder with messages the icon stays disabled.
    app.press("Inbox").unwrap();
    app.wait_for_within("Lunch on Friday", WAIT).unwrap();
    assert!(disabled(app));
}

#[test]
fn erase_junk_mail_permanently_deletes_the_junk_messages() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap
        .state()
        .mailboxes
        .push(FakeMailbox::new("Junk").with_attribute("\\Junk"));
    mail.imap
        .state()
        .mailbox_mut("Junk")
        .append_simple("Junk offer one");
    mail.imap
        .state()
        .mailbox_mut("Junk")
        .append_simple("Junk offer two");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    let junk = pollster::block_on(mail.client.list_folders(account))
        .unwrap()
        .into_iter()
        .find(|folder| folder.role == Some(FolderRole::Junk))
        .expect("the Junk folder");

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();
    app.right_click("id:sidebar-scroll >> text:Junk").unwrap();
    app.choose_menu_item("Erase Junk mail").unwrap();
    let question = asked(app);
    assert!(question.contains("Erase Junk mail?"), "{question}");
    answer(app, "Erase Junk mail");
    wait_until("the server Junk is empty", || {
        mail.on_server("Junk").is_empty()
    });
    wait_until("local Junk is empty", || {
        pollster::block_on(mail.client.list_messages(junk.id, ListQuery::new(100)))
            .unwrap()
            .is_empty()
    });
    assert!(mail.has_folder("Junk"));
}

#[test]
fn erase_junk_mail_on_unified_junk_clears_every_accounts_junk() {
    let mail = TestMail::start();
    let alice = mail.account.expect("an account");
    mail.imap
        .state()
        .mailboxes
        .push(FakeMailbox::new("Junk").with_attribute("\\Junk"));
    mail.imap
        .state()
        .mailbox_mut("Junk")
        .append_simple("Alice junk");
    pollster::block_on(mail.client.sync_account(alice)).unwrap();

    let mut bob = ServerState::new("bob", "pw");
    bob.inbox().append_simple("Bob inbox");
    let mut bob_junk = FakeMailbox::new("Junk").with_attribute("\\Junk");
    bob_junk.append_simple("Bob junk");
    bob.mailboxes.push(bob_junk);
    let (bob_server, _bob_account) = mail.add_account(bob);

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("4 unread").unwrap();
    app.right_click("id:sidebar-scroll >> text:Junk").unwrap();
    app.choose_menu_item("Erase Junk mail").unwrap();
    let question = asked(app);
    assert!(question.contains("Erase Junk mail?"), "{question}");
    answer(app, "Erase Junk mail");
    wait_until("both server Junks are empty", || {
        mail.on_server("Junk").is_empty()
            && bob_server.state().mailbox_mut("Junk").messages.is_empty()
    });
}

#[test]
fn empty_trash_permanently_deletes_the_trash_messages() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap
        .state()
        .mailbox_mut("Trash")
        .append_simple("Old trash one");
    mail.imap
        .state()
        .mailbox_mut("Trash")
        .append_simple("Old trash two");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    let trash = pollster::block_on(mail.client.list_folders(account))
        .unwrap()
        .into_iter()
        .find(|folder| folder.role == Some(FolderRole::Trash))
        .expect("the Trash folder");

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("3 unread").unwrap();
    app.right_click("id:sidebar-scroll >> text:Trash").unwrap();
    app.choose_menu_item("Empty Trash").unwrap();
    let question = asked(app);
    assert!(question.contains("Empty Trash"), "{question}");
    answer(app, "Empty Trash");
    wait_until("the server Trash is empty", || {
        mail.on_server("Trash").is_empty()
    });
    wait_until("local Trash is empty", || {
        pollster::block_on(mail.client.list_messages(trash.id, ListQuery::new(100)))
            .unwrap()
            .is_empty()
    });
    assert!(mail.has_folder("Trash"));
}

#[test]
fn empty_trash_on_unified_trash_clears_every_accounts_trash() {
    let mail = TestMail::start();
    let alice = mail.account.expect("an account");
    mail.imap
        .state()
        .mailbox_mut("Trash")
        .append_simple("Alice trash");
    pollster::block_on(mail.client.sync_account(alice)).unwrap();

    let mut bob = ServerState::new("bob", "pw");
    bob.inbox().append_simple("Bob inbox");
    let mut bob_trash = FakeMailbox::new("Trash").with_attribute("\\Trash");
    bob_trash.append_simple("Bob trash");
    bob.mailboxes.push(bob_trash);
    let (bob_server, _bob_account) = mail.add_account(bob);

    let (mut desktop, _main) = mail.open();
    let app = &mut desktop.app;
    app.wait_for("4 unread").unwrap();
    app.right_click("id:sidebar-scroll >> text:Trash").unwrap();
    app.choose_menu_item("Empty Trash").unwrap();
    let question = asked(app);
    assert!(question.contains("Empty Trash"), "{question}");
    answer(app, "Empty Trash");
    wait_until("both server Trashes are empty", || {
        mail.on_server("Trash").is_empty()
            && bob_server.state().mailbox_mut("Trash").messages.is_empty()
    });
}

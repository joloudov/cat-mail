//! Headless tests for the Drafts list combining local and server-side drafts.

use super::{TestMail, WAIT};

#[test]
fn server_and_local_drafts_both_appear_in_drafts() {
    let mail = TestMail::start();
    mail.imap
        .state()
        .mailbox_mut("Drafts")
        .append_text("From another client", "Written there.\r\n");
    mail.local_draft("Local draft");

    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.press(&main.at("Drafts")).unwrap();
    app.wait_for_within("From another client", WAIT).unwrap();
    app.wait_for_within("Local draft", WAIT).unwrap();

    // One arriving while they are shown is listed too.
    mail.imap
        .state()
        .mailbox_mut("Drafts")
        .append_text("Another one", "Written there too.\r\n");
    let account = mail.account.expect("an account");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    app.wait_for_within("Another one", WAIT).unwrap();
}

#[test]
fn a_server_draft_opens_in_the_composer_from_edit() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap.state().mailbox_mut("Drafts").append(
        b"From: Alice <alice@example.com>\r\n\
          To: bob@example.com\r\n\
          Subject: From phone\r\n\
          Message-ID: <from-phone@example.com>\r\n\
          \r\n\
          Written there.\r\n",
        &["\\Draft"],
    );
    pollster::block_on(mail.client.sync_account(account)).unwrap();

    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.press(&main.at("Drafts")).unwrap();
    app.wait_for_within(&main.at("From phone"), WAIT).unwrap();
    app.press(&main.at("From phone")).unwrap();
    app.wait_for_within(&main.at("label:Edit"), WAIT).unwrap();
    app.press(&main.at("Edit")).unwrap();

    let composer = desktop.window("From phone");
    desktop
        .app
        .wait_for_within(&composer.at("label:Send"), WAIT)
        .unwrap();
    let drafts = pollster::block_on(mail.client.list_drafts(Some(account))).unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].subject, "From phone");
    assert!(
        pollster::block_on(mail.client.list_server_drafts(Some(account)))
            .unwrap()
            .is_empty(),
        "the imported draft is now local and queued to replace the server copy"
    );
}

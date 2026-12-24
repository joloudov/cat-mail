//! Headless tests for the Drafts list combining local and server-side drafts.

use catmail_core::{DraftBody, DraftContent};

use super::{TestMail, WAIT};

#[test]
fn server_and_local_drafts_both_appear_in_drafts() {
    let mail = TestMail::start();
    let account = mail.account.expect("an account");
    mail.imap
        .state()
        .mailbox_mut("Drafts")
        .append_text("From another client", "Written there.\r\n");
    pollster::block_on(mail.client.create_draft(
        account,
        None,
        DraftContent {
            subject: "Local draft".into(),
            body: DraftBody::plain("Written here."),
            ..DraftContent::default()
        },
        Vec::new(),
    ))
    .unwrap();
    pollster::block_on(mail.client.sync_account(account)).unwrap();

    let (mut desktop, main) = mail.open();
    let app = &mut desktop.app;
    app.press(&main.at("Drafts")).unwrap();
    app.wait_for_within("From another client", WAIT).unwrap();
    app.wait_for_within("Local draft", WAIT).unwrap();
    // Header selection and filter controls stay available in Drafts too.
    app.wait_for_within(&main.at("label:Select all"), WAIT)
        .unwrap();
    app.wait_for_within(&main.at("label:Filter"), WAIT).unwrap();

    // One arriving while they are shown is listed too.
    mail.imap
        .state()
        .mailbox_mut("Drafts")
        .append_text("Another one", "Written there too.\r\n");
    pollster::block_on(mail.client.sync_account(account)).unwrap();
    app.wait_for_within("Another one", WAIT).unwrap();
}

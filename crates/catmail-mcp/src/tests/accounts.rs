//! End-to-end tests for adding a mail account through MCP.

use catmail_testkit::{FakeSmtp, SmtpState};

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_adds_a_verified_account_within_its_scope() {
    let f = Fixture::new(ServeOptions::default()).await;
    let mut state = ServerState::new("bob", "pw");
    state.inbox().append_simple("for bob");
    let bob_imap = FakeImap::start(state).await;
    let bob_smtp = FakeSmtp::start(SmtpState::new("bob", "pw")).await;
    let arguments = json!({
        "email": "bob@example.com",
        "display_name": "Bob",
        "username": "bob",
        "password": "pw",
        "imap_host": "127.0.0.1",
        "imap_port": bob_imap.port(),
        "imap_security": "plain",
        "smtp_host": "127.0.0.1",
        "smtp_port": bob_smtp.port(),
        "smtp_security": "plain",
    });

    // A token limited to another address cannot add this account.
    let alice_only = f.token(
        "alice-only",
        Access {
            tier: Tier::SendUnasked,
            accounts: Some(vec!["alice@example.com".into()]),
        },
    );
    let denied = f
        .call_result_as(&alice_only, "add_account", arguments.clone())
        .await;
    assert_eq!(denied["isError"], json!(true), "{denied}");
    let text = denied["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("invalid"), "{text}");
    assert_eq!(
        f.call("list_accounts", json!({})).await["accounts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // A token scoped to the new address may add it.
    let bob_only = f.token(
        "bob-onboarding",
        Access {
            tier: Tier::SendUnasked,
            accounts: Some(vec!["bob@example.com".into()]),
        },
    );
    let added = f.call_as(&bob_only, "add_account", arguments.clone()).await;
    assert_eq!(added["email"], "bob@example.com");
    assert_eq!(added["sends_as"], json!(["Bob <bob@example.com>"]));
    let bob = added["id"].as_i64().unwrap();
    let accounts = f.call_as(&bob_only, "list_accounts", json!({})).await;
    assert_eq!(
        accounts["accounts"].as_array().unwrap().len(),
        1,
        "{accounts}"
    );
    assert_eq!(accounts["accounts"][0]["email"], "bob@example.com");

    // The verified account syncs and lists the new mailbox's messages.
    f.call("sync", json!({"account": bob})).await;
    let inbox = f.folder(bob, "INBOX").await;
    let messages = f.call("list_messages", json!({"folder": inbox})).await;
    assert_eq!(messages["messages"][0]["subject"], "for bob");

    // Bad credentials fail without storing an account.
    let bad = f
        .call_result(
            "add_account",
            json!({
                "email": "carol@example.com",
                "username": "bob",
                "password": "wrong",
                "imap_host": "127.0.0.1",
                "imap_port": bob_imap.port(),
                "imap_security": "plain",
                "smtp_host": "127.0.0.1",
                "smtp_port": bob_smtp.port(),
                "smtp_security": "plain",
            }),
        )
        .await;
    assert_eq!(bad["isError"], json!(true), "{bad}");
    let text = bad["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("auth"), "{text}");
    assert_eq!(
        f.call("list_accounts", json!({})).await["accounts"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn an_account_password_is_not_logged() {
    let arguments = json!({
        "email": "bob@example.com",
        "username": "bob",
        "display_name": "Bob",
        "password": "hunter2-secret",
        "imap_host": "imap.example.com",
        "imap_security": "tls",
        "smtp_host": "smtp.example.com",
        "smtp_security": "tls",
    });
    let logged = crate::tools::logged("add_account", arguments.as_object());
    let logged: Value = serde_json::from_str(&logged).unwrap();
    assert_eq!(
        logged,
        json!({
            "email": "bob@example.com",
            "username": "bob",
            "display_name": "Bob",
            "password": "<14 chars>",
            "imap_host": "imap.example.com",
            "imap_security": "<3 chars>",
            "smtp_host": "smtp.example.com",
            "smtp_security": "<3 chars>",
        })
    );
}

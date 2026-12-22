//! Tests listing a unified view of matching folders across accounts.

use catmail_core::{
    AccountId, FolderRole, ListQuery, MessageSummary, UNIFIED_PATH_SEP, UnifiedFolder,
};
use catmail_testkit::{FakeMailbox, ServerState};

mod common;

use common::{Env, synced_env};

fn alice() -> ServerState {
    let mut state = ServerState::new("alice", "pw");
    state.inbox().append_simple("alice inbox");
    let mut sent = FakeMailbox::new("Sent").with_attribute("\\Sent");
    sent.append_simple("alice sent");
    state.mailboxes.push(sent);
    let mut projects = FakeMailbox::new("Projects");
    projects.append_simple("alice projects");
    state.mailboxes.push(projects);
    let mut year = FakeMailbox::new("Projects/2026");
    year.append_simple("alice 2026");
    state.mailboxes.push(year);
    state
}

fn bob() -> ServerState {
    let mut state = ServerState::new("bob", "pw");
    state.inbox().append_simple("bob inbox");
    let mut sent = FakeMailbox::new("Sent").with_attribute("\\Sent");
    sent.append_simple("bob sent");
    state.mailboxes.push(sent);
    let mut projects = FakeMailbox::new("Projects");
    projects.delimiter = '.';
    projects.append_simple("bob projects");
    state.mailboxes.push(projects);
    let mut year = FakeMailbox::new("Projects.2026");
    year.delimiter = '.';
    year.append_simple("bob 2026");
    state.mailboxes.push(year);
    state
}

fn subjects(mut messages: Vec<MessageSummary>) -> Vec<String> {
    let mut subjects: Vec<String> = messages
        .drain(..)
        .map(|m| m.subject.unwrap_or_default())
        .collect();
    subjects.sort();
    subjects
}

async fn list(env: &Env, folder: UnifiedFolder) -> Vec<String> {
    let query = ListQuery::new(50);
    subjects(env.client.list_unified(folder, None, query).await.unwrap())
}

async fn list_in(env: &Env, folder: UnifiedFolder, accounts: Vec<AccountId>) -> Vec<String> {
    let query = ListQuery::new(50);
    subjects(
        env.client
            .list_unified(folder, Some(accounts), query)
            .await
            .unwrap(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn unified_list_merges_matching_folders_across_accounts() {
    let env = synced_env(alice()).await;
    let (_fake, _bob) = env.add_fake_account(bob(), "bob@example.com").await;

    assert_eq!(
        list(&env, UnifiedFolder::Role(FolderRole::Inbox)).await,
        ["alice inbox", "bob inbox"]
    );
    assert_eq!(
        list(&env, UnifiedFolder::Role(FolderRole::Sent)).await,
        ["alice sent", "bob sent"]
    );
    assert_eq!(
        list(&env, UnifiedFolder::Path("Projects".into())).await,
        ["alice projects", "bob projects"]
    );
    assert_eq!(
        list(
            &env,
            UnifiedFolder::Path(format!("Projects{UNIFIED_PATH_SEP}2026"))
        )
        .await,
        ["alice 2026", "bob 2026"]
    );
    // Role folders merge by role, not by their server path.
    assert!(
        list(&env, UnifiedFolder::Path("Sent".into()))
            .await
            .is_empty()
    );
    assert!(
        list(&env, UnifiedFolder::Path("Missing".into()))
            .await
            .is_empty()
    );
    // A scoped list only spans the requested accounts.
    let alice = env.client.list_accounts().await.unwrap()[0].id;
    assert_eq!(
        list_in(&env, UnifiedFolder::Path("Projects".into()), vec![alice]).await,
        ["alice projects"]
    );
    assert!(
        list_in(&env, UnifiedFolder::Path("Projects".into()), vec![])
            .await
            .is_empty()
    );
}

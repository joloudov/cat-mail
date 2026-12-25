-- Conversations: the messages of an account that belong together, wherever they are
-- (a reply in Sent with what it answers in INBOX). Grouped as messages are stored
-- (catmail_store::messages, threads.rs; docs/architecture/storage.md).

-- One row per conversation. On Gmail it is one X-GM-THRID (stored as its bits, like
-- messages.gm_msgid); on a standard account gm_thrid is NULL and thread_refs says which
-- Message-IDs it holds. The unique index also finds an account's rows when the account
-- goes (NULLs don't collide in it).
CREATE TABLE threads (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    gm_thrid   INTEGER,
    UNIQUE (id, account_id),
    UNIQUE (account_id, gm_thrid)
) STRICT;

-- On a standard account, the conversation of each Message-ID a stored message has or
-- refers to (In-Reply-To, References), whether or not the message it names is stored: a
-- message joins the conversations of the IDs it names, in whichever order they arrive.
CREATE TABLE thread_refs (
    account_id     INTEGER NOT NULL,
    message_id_hdr TEXT    NOT NULL, -- without brackets, as in messages
    thread_id      INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id_hdr),
    FOREIGN KEY (thread_id, account_id) REFERENCES threads(id, account_id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX thread_refs_thread ON thread_refs (thread_id);

-- The message's conversation, of its own account (the repository sees to that: ADD
-- COLUMN can't add a composite key). NULL only in rows stored before this migration,
-- until the store is next opened: Store::open groups them from the headers they came
-- with.
ALTER TABLE messages ADD COLUMN thread_id INTEGER REFERENCES threads(id);

-- A conversation's messages; with NULL first in it, also the rows not grouped yet.
CREATE INDEX messages_thread ON messages (thread_id);

-- A conversation goes with its last message, whoever deletes it (sync, a local delete,
-- a folder or an account going), and its thread_refs with it.
CREATE TRIGGER messages_thread_delete AFTER DELETE ON messages
WHEN old.thread_id IS NOT NULL BEGIN
    DELETE FROM threads
    WHERE id = old.thread_id
      AND NOT EXISTS (SELECT 1 FROM messages WHERE thread_id = old.thread_id);
END;

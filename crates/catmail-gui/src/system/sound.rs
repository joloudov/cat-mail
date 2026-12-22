//! Quiet sound effects for mail actions, controlled by `Settings::play_sounds`.
//!
//! Four embedded WAV cues share one family: a rising chime for arriving mail, a quick
//! confirmation for sending, a soft drop for archive and a lower muted drop for delete.
//! They are decoded once into nsh's `Sound` when the engine opens, so each play starts
//! immediately; without audio support or GStreamer they stay silent after one warning.

use std::cell::RefCell;

use nsh_core::prelude::*;

use crate::shell;

/// The embedded cues, one per mail action.
pub(crate) enum Effect {
    MailArrived,
    MessageSent,
    MessageArchived,
    MessageDeleted,
}

const NEW_MAIL: &[u8] = include_bytes!("../../assets/sounds/new-mail.wav");
const SENT: &[u8] = include_bytes!("../../assets/sounds/sent.wav");
const ARCHIVED: &[u8] = include_bytes!("../../assets/sounds/archived.wav");
const DELETED: &[u8] = include_bytes!("../../assets/sounds/deleted.wav");

/// Kept below the system's own alerts; the sounds themselves peak around half scale.
const VOLUME: f32 = 0.55;

struct Loaded {
    new_mail: Sound,
    sent: Sound,
    archived: Sound,
    deleted: Sound,
}

thread_local! {
    /// Decoded cues live on the engine thread and unload when it exits.
    static LOADED: RefCell<Option<Loaded>> = const { RefCell::new(None) };
}

/// Preloads the cues in the app root once the engine opens. Failure leaves every play a
/// no-op: sounds are optional feedback and must not keep mail from working.
pub(crate) fn start() {
    shell::in_root(async move {
        match load().await {
            Ok(sounds) => LOADED.with_borrow_mut(|slot| *slot = Some(sounds)),
            Err(error) => tracing::warn!(%error, "couldn't load the mail sounds"),
        }
    });
}

async fn load() -> Result<Loaded, String> {
    let new_mail = load_one(NEW_MAIL).await?;
    let sent = load_one(SENT).await?;
    let archived = load_one(ARCHIVED).await?;
    let deleted = load_one(DELETED).await?;
    Ok(Loaded {
        new_mail,
        sent,
        archived,
        deleted,
    })
}

async fn load_one(bytes: &'static [u8]) -> Result<Sound, String> {
    load_sound(bytes).await.map_err(|error| error.to_string())
}

/// Plays `effect` if sounds are enabled and loaded.
pub(crate) fn play(effect: Effect) {
    if !shell::settings().play_sounds {
        return;
    }
    LOADED.with_borrow(|loaded| {
        let Some(loaded) = loaded.as_ref() else {
            return;
        };
        let sound = match effect {
            Effect::MailArrived => &loaded.new_mail,
            Effect::MessageSent => &loaded.sent,
            Effect::MessageArchived => &loaded.archived,
            Effect::MessageDeleted => &loaded.deleted,
        };
        sound.play(VOLUME, 1.0);
    });
}

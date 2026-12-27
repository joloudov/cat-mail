//! What a subject line is about, without what mail programs add to it.
//!
//! `Re: [list] Lunch`, `AW: Lunch` and `Fwd: lunch` are all about `lunch`. Conversations
//! are told apart by it (a reply with another subject starts a new one), and a reply or a
//! forward written here doesn't get a second prefix.

/// What replies start with, lowercase, without the colon.
const REPLY: &[&str] = &[
    "re", "aw", "sv", "antw", "odp", "res", "ynt", "回复", "答复", "回覆", "答覆", "返信",
];

/// What forwards start with, lowercase, without the colon.
const FORWARD: &[&str] = &[
    "fwd", "fw", "wg", "tr", "rv", "enc", "doorst", "pd", "vs", "vb", "vl", "转发", "轉寄", "轉發",
    "転送",
];

/// Returns whether `subject` starts as a reply does (`Re:`, `AW:`, `回复：`, `RE[2]:`).
pub fn has_reply_prefix(subject: &str) -> bool {
    after_prefix(subject.trim().to_lowercase().as_str(), REPLY).is_some()
}

/// Returns whether `subject` starts as a forward does (`Fwd:`, `FW:`, `WG:`, `转发：`).
pub fn has_forward_prefix(subject: &str) -> bool {
    after_prefix(subject.trim().to_lowercase().as_str(), FORWARD).is_some()
}

/// Returns what `subject` is about: lowercase, spaces collapsed, without the reply and
/// forward prefixes, the bracketed tags before the text (a mailing list's `[list]`, a
/// gateway's `[EXTERNAL]`) and a `(fwd)` at the end. Follows the base subject of RFC 5256
/// (section 2.1), with the prefixes of more languages.
///
/// A tag is only dropped when text follows it, so `[draft]` stays as it is; a subject that
/// is nothing but prefixes gives an empty string.
pub fn base_subject(subject: &str) -> String {
    let lower = subject.to_lowercase();
    let spaced = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rest = spaced.as_str();
    loop {
        let before = rest;
        if let Some(without) = rest.strip_suffix("(fwd)") {
            rest = without.trim_end();
        }
        if let Some(after) = after_prefix(rest, REPLY).or_else(|| after_prefix(rest, FORWARD)) {
            rest = after.trim_start();
        } else if let Some(after) = after_tag(rest) {
            rest = after;
        } else if let Some(inner) = rest.strip_prefix("[fwd:")
            && let Some(inner) = inner.strip_suffix(']')
        {
            // "[Fwd: Lunch]", as some programs wrap what they forward.
            rest = inner.trim();
        }
        if rest == before {
            return rest.to_owned();
        }
    }
}

/// The rest of lowercase `subject` after one of `words`, an optional count (`[2]`, `(2)`)
/// and a colon of either width.
fn after_prefix<'a>(subject: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|word| {
        let rest = after_count(subject.strip_prefix(word)?.trim_start()).trim_start();
        rest.strip_prefix(':').or_else(|| rest.strip_prefix('：'))
    })
}

/// `rest` without a leading `[2]` or `(2)`.
fn after_count(rest: &str) -> &str {
    for (open, close) in [('[', ']'), ('(', ')')] {
        if let Some(inner) = rest.strip_prefix(open)
            && let Some((count, after)) = inner.split_once(close)
            && !count.is_empty()
            && count.bytes().all(|b| b.is_ascii_digit())
        {
            return after;
        }
    }
    rest
}

/// The text after a leading `[tag]`, if there is any.
fn after_tag(subject: &str) -> Option<&str> {
    let (tag, after) = subject.strip_prefix('[')?.split_once(']')?;
    let after = after.trim_start();
    (!tag.contains('[') && !after.is_empty()).then_some(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_in_any_language_and_number_are_dropped() {
        for subject in [
            "Lunch",
            "  lunch ",
            "Re: Lunch",
            "RE: Re: FW: Lunch",
            "AW: WG: Lunch",
            "Re[2]: Lunch",
            "Re (3): Lunch",
            "回复：Lunch",
            "答复: 转发： Lunch",
            "Fwd:Lunch",
            "Lunch (fwd)",
            "[Fwd: Re: Lunch]",
        ] {
            assert_eq!(base_subject(subject), "lunch", "{subject}");
        }
        assert_eq!(
            base_subject("Re:\tLunch   on\r\n Friday"),
            "lunch on friday"
        );
    }

    #[test]
    fn words_that_only_look_like_a_prefix_stay() {
        assert_eq!(base_subject("Refund: order 5"), "refund: order 5");
        assert_eq!(base_subject("Re Lunch"), "re lunch");
        assert_eq!(base_subject("Re[x]: Lunch"), "re[x]: lunch");
        assert_eq!(base_subject("Dinner (was: Lunch)"), "dinner (was: lunch)");
    }

    #[test]
    fn tags_before_the_text_are_dropped() {
        assert_eq!(base_subject("[list] Lunch"), "lunch");
        assert_eq!(base_subject("Re: [list] [EXTERNAL] Re: Lunch"), "lunch");
        assert_eq!(base_subject("Lunch [soon]"), "lunch [soon]");
        // Nothing would be left.
        assert_eq!(base_subject("[draft]"), "[draft]");
        assert_eq!(base_subject("Re: [draft]"), "[draft]");
    }

    #[test]
    fn nothing_but_prefixes_is_no_subject() {
        assert_eq!(base_subject(""), "");
        assert_eq!(base_subject("Re:"), "");
        assert_eq!(base_subject(" Re: Fwd： "), "");
    }

    #[test]
    fn replies_and_forwards_are_told_by_how_they_start() {
        assert!(has_reply_prefix(" RE: hello"));
        assert!(has_reply_prefix("回复：你好"));
        assert!(has_reply_prefix("AW: hallo"));
        assert!(!has_reply_prefix("Fwd: hello"));
        assert!(!has_reply_prefix("[list] Re: hello"));
        assert!(has_forward_prefix("Fwd：报告"));
        assert!(has_forward_prefix("FW: hello"));
        assert!(!has_forward_prefix("Re: Fwd: hello"));
    }
}

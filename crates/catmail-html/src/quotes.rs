//! Folds the trailing quoted reply at the end of a message into a native `<details>`.
//!
//! This runs on sanitized HTML and only rewrites the outermost trailing `<blockquote>` plus
//! its attribution line. Messages without visible text before the quote (forwards), text
//! after it (inline replies), or an unrecognized attribution are left unchanged.

use crate::text::{escape, text, visible};

/// Labels shown in the fold summary; `show` while closed and `hide` while expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuoteLabels<'a> {
    pub show: &'a str,
    pub hide: &'a str,
}

struct Node {
    start: usize,
    end: usize,
    /// Lower-case tag name, or `None` for a text node.
    tag: Option<String>,
    parent: Option<usize>,
    children: Vec<usize>,
}

struct Tree {
    nodes: Vec<Node>,
    roots: Vec<usize>,
}

impl Tree {
    fn parse(html: &str) -> Option<Self> {
        let bytes = html.as_bytes();
        let mut nodes = Vec::new();
        let mut roots = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        let mut pos = 0;
        while pos < bytes.len() {
            if bytes[pos] != b'<' {
                let end = bytes[pos..]
                    .iter()
                    .position(|&b| b == b'<')
                    .map_or(bytes.len(), |offset| pos + offset);
                let id = nodes.len();
                let parent = stack.last().copied();
                nodes.push(Node {
                    start: pos,
                    end,
                    tag: None,
                    parent,
                    children: Vec::new(),
                });
                attach(&mut nodes, &mut roots, id, parent);
                pos = end;
                continue;
            }
            let tag_end = tag_end(bytes, pos)?;
            let inner = html.get(pos + 1..tag_end - 1)?.trim();
            if inner.is_empty() || inner.starts_with('!') || inner.starts_with('?') {
                pos = tag_end;
                continue;
            }
            if let Some(name) = inner.strip_prefix('/') {
                let name = tag_name(name).to_ascii_lowercase();
                let mut found = None;
                while let Some(id) = stack.pop() {
                    if nodes[id].tag.as_deref() == Some(name.as_str()) {
                        found = Some(id);
                        break;
                    }
                }
                let id = found?;
                nodes[id].end = tag_end;
                pos = tag_end;
                continue;
            }
            let (name, self_closing) = if let Some(name) = inner.strip_suffix('/') {
                (tag_name(name).to_ascii_lowercase(), true)
            } else {
                (tag_name(inner).to_ascii_lowercase(), false)
            };
            let id = nodes.len();
            let parent = stack.last().copied();
            nodes.push(Node {
                start: pos,
                end: tag_end,
                tag: Some(name.clone()),
                parent,
                children: Vec::new(),
            });
            attach(&mut nodes, &mut roots, id, parent);
            if self_closing || is_void(&name) {
                pos = tag_end;
                continue;
            }
            if name == "style" || name == "script" || name == "title" || name == "textarea" {
                let close = format!("</{name}");
                let offset = find_ignore_case(&html[tag_end..], &close)?;
                let close_end = tag_end + offset + close.len();
                let rest = html.get(close_end..)?;
                let after_name = rest.find('>')?;
                nodes[id].end = close_end + after_name + 1;
                pos = nodes[id].end;
                continue;
            }
            stack.push(id);
            pos = tag_end;
        }
        if !stack.is_empty() {
            return None;
        }
        Some(Self { nodes, roots })
    }

    fn text_of(&self, html: &str, id: usize) -> String {
        text(&html[self.nodes[id].start..self.nodes[id].end])
    }
}

fn attach(nodes: &mut [Node], roots: &mut Vec<usize>, id: usize, parent: Option<usize>) {
    if let Some(parent) = parent {
        nodes[parent].children.push(id);
    } else {
        roots.push(id);
    }
}

fn tag_end(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut quote = None;
    let mut ix = pos + 1;
    while ix < bytes.len() {
        match (quote, bytes[ix]) {
            (Some(q), b) if b == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(bytes[ix]),
            (None, b'>') => return Some(ix + 1),
            _ => {}
        }
        ix += 1;
    }
    None
}

fn tag_name(inner: &str) -> &str {
    inner
        .trim_start()
        .split(|c: char| c.is_whitespace() || c == '/')
        .next()
        .unwrap_or_default()
}

fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn find_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

fn has_ancestor(tree: &Tree, node: &Node, tag: &str) -> bool {
    let mut current = node.parent;
    while let Some(id) = current {
        let parent = &tree.nodes[id];
        if parent.tag.as_deref() == Some(tag) {
            return true;
        }
        current = parent.parent;
    }
    false
}

/// Returns whether `node` is at the end of the message: after it, every ancestor has only
/// whitespace text siblings left, so no visible content or markup follows the quote.
fn is_trailing(html: &str, tree: &Tree, node: &Node) -> bool {
    let mut current = node.parent;
    let mut end = node.end;
    while let Some(id) = current {
        let parent = &tree.nodes[id];
        let Some(pos) = parent
            .children
            .iter()
            .position(|&child| tree.nodes[child].start < end && tree.nodes[child].end > end - 1)
        else {
            return false;
        };
        for &sibling in &parent.children[pos + 1..] {
            let sibling = &tree.nodes[sibling];
            if sibling.tag.is_some() || !html[sibling.start..sibling.end].trim().is_empty() {
                return false;
            }
        }
        end = parent.end;
        current = parent.parent;
    }
    for &root in &tree.roots {
        if root == node.parent.unwrap_or(usize::MAX) {
            continue;
        }
        let root_node = &tree.nodes[root];
        if root_node.start >= end
            && (root_node.tag.is_some() || !html[root_node.start..root_node.end].trim().is_empty())
        {
            return false;
        }
    }
    true
}

/// Wraps the outermost trailing `<blockquote>` (with its preceding attribution line) in a
/// native closed `<details>`. Returns `html` unchanged when the trailing quote cannot be
/// identified safely or has no visible text before it.
pub fn fold_trailing_quote(html: &str, labels: QuoteLabels<'_>) -> String {
    let Some(tree) = Tree::parse(html) else {
        return html.to_owned();
    };
    let Some(quote_id) = tree
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            node.tag.as_deref() == Some("blockquote")
                && is_trailing(html, &tree, node)
                && !has_ancestor(&tree, node, "details")
        })
        .min_by_key(|(_, node)| node.start)
        .map(|(id, _)| id)
    else {
        return html.to_owned();
    };
    let quote = &tree.nodes[quote_id];
    let siblings = quote.parent.map_or(tree.roots.as_slice(), |parent| {
        tree.nodes[parent].children.as_slice()
    });
    let Some(quote_pos) = siblings.iter().position(|&id| id == quote_id) else {
        return html.to_owned();
    };
    // Find the nearest preceding sibling with visible text; whitespace, `<br>`, and empty
    // wrappers between the attribution and quote stay inside the folded region.
    let mut attribution = None;
    for &id in siblings[..quote_pos].iter().rev() {
        let node = &tree.nodes[id];
        let slice = &html[node.start..node.end];
        if node.tag.is_none() && slice.trim().is_empty() {
            continue;
        }
        if node.tag.is_some() && tree.text_of(html, id).trim().is_empty() {
            continue;
        }
        attribution = Some(id);
        break;
    }
    let Some(attribution_id) = attribution else {
        return html.to_owned();
    };
    let attr = &tree.nodes[attribution_id];
    let attr_text = tree.text_of(html, attribution_id);
    let attr_text = attr_text.trim();
    if attr_text.is_empty()
        || attr_text.len() > 1000
        || !attr_text
            .to_ascii_lowercase()
            .trim_end()
            .ends_with("wrote:")
    {
        return html.to_owned();
    }
    let start = attr.start;
    let prefix_text = text(&html[..start]);
    let has_visible_prefix = visible(&prefix_text).chars().any(|c| !c.is_whitespace());
    if !has_visible_prefix {
        return html.to_owned();
    }
    let show = escape(labels.show);
    let hide = escape(labels.hide);
    format!(
        "{before}<details class=\"catmail-quote-fold\"><summary>\
         <span class=\"catmail-quote-show\">{show}</span>\
         <span class=\"catmail-quote-hide\">{hide}</span></summary>{wrapped}</details>{after}",
        before = &html[..start],
        wrapped = &html[start..quote.end],
        after = &html[quote.end..],
    )
}

/// Renders plain text in reader-preformatted HTML, folding a trailing quoted block (with its
/// preceding attribution line) into the same native `<details>` when present and safe.
pub fn plain_text_html(text: &str, labels: Option<QuoteLabels<'_>>) -> String {
    const PRE: &str = "<pre style=\"white-space: pre-wrap; font-family: inherit; margin: 0\">";
    let folded = labels.and_then(|labels| {
        let lines: Vec<&str> = text.split('\n').collect();
        let last = lines.iter().rposition(|line| !line.trim().is_empty())?;
        if !lines[last].trim_start().starts_with('>') {
            return None;
        }
        let mut quote_start = last;
        while quote_start > 0 && lines[quote_start - 1].trim_start().starts_with('>') {
            quote_start -= 1;
        }
        let mut attr = quote_start.checked_sub(1)?;
        while attr > 0 && lines[attr].trim().is_empty() {
            attr -= 1;
        }
        let attr_text = lines[attr].trim();
        if attr_text.is_empty()
            || attr_text.len() > 1000
            || !attr_text
                .to_ascii_lowercase()
                .trim_end()
                .ends_with("wrote:")
        {
            return None;
        }
        if !lines[..attr]
            .iter()
            .any(|line| !visible(line).chars().all(char::is_whitespace))
        {
            return None;
        }
        let before = lines[..attr].join("\n") + "\n";
        let quoted = lines[attr..].join("\n");
        let show = escape(labels.show);
        let hide = escape(labels.hide);
        Some(format!(
            "{PRE}{before}</pre><details class=\"catmail-quote-fold\"><summary>\
             <span class=\"catmail-quote-show\">{show}</span>\
             <span class=\"catmail-quote-hide\">{hide}</span></summary>{PRE}{quoted}</pre></details>",
            before = escape(&before),
            quoted = escape(&quoted),
        ))
    });
    folded.unwrap_or_else(|| format!("{PRE}{}</pre>", escape(text)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sanitize_html;

    fn fold(html: &str) -> String {
        fold_trailing_quote(
            html,
            QuoteLabels {
                show: "Show quoted text",
                hide: "Hide quoted text",
            },
        )
    }

    #[test]
    fn folds_a_trailing_reply_quote_with_its_attribution() {
        let raw = r#"<div class="catmail-text"><p>Thanks!</p></div>
            <div class="catmail-quote">
              <div>On 2026-11-02 09:30, A wrote:</div>
              <blockquote type="cite"><p>Old message</p><blockquote><p>Older</p></blockquote></blockquote>
            </div>"#;
        let html = sanitize_html(raw);
        let folded = fold(&html);
        assert!(
            folded.contains("<details class=\"catmail-quote-fold\"><summary>"),
            "{folded}"
        );
        assert!(folded.contains("Show quoted text"), "{folded}");
        assert!(folded.contains("Hide quoted text"), "{folded}");
        let details_at = folded.find("<details").unwrap();
        let attr_at = folded.find("On 2026-11-02").unwrap();
        let quote_end = folded.rfind("</blockquote>").unwrap();
        let details_end = folded.rfind("</details>").unwrap();
        assert!(details_at < attr_at && quote_end < details_end, "{folded}");
        assert!(folded.contains("Old message"), "{folded}");
        assert_eq!(fold(&folded), folded, "folding is idempotent");
    }

    #[test]
    fn skips_forwards_without_visible_text_before_the_quote() {
        let html = sanitize_html(
            r#"<style>p{color:red}</style>
               <div><div>On 2026-11-02 09:30, A wrote:</div><blockquote><p>Old</p></blockquote></div>"#,
        );
        assert_eq!(fold(&html), html, "no visible text before the quote");
    }

    #[test]
    fn skips_inline_replies_with_text_after_the_quote() {
        let html = sanitize_html(
            r#"<p>My reply</p>
               <div><div>On 2026-11-02 09:30, A wrote:</div><blockquote><p>Old</p></blockquote></div>
               <p>More reply</p>"#,
        );
        assert_eq!(fold(&html), html);
    }

    #[test]
    fn requires_a_recognized_attribution_line() {
        let html = sanitize_html(
            r#"<p>My reply</p><div><p>Some earlier paragraph</p><blockquote><p>Old</p></blockquote></div>"#,
        );
        assert_eq!(fold(&html), html);
    }

    #[test]
    fn escapes_labels_and_keeps_them_out_of_markup() {
        let html = sanitize_html(
            r#"<p>Body</p><div><div>On 2026-11-02 09:30, A wrote:</div><blockquote><p>Old</p></blockquote></div>"#,
        );
        let folded = fold_trailing_quote(
            &html,
            QuoteLabels {
                show: "<Show & \"quoted\">",
                hide: "Hide <now>",
            },
        );
        assert!(folded.contains("&lt;Show &amp; &quot;quoted&quot;&gt;"));
        assert!(folded.contains("Hide &lt;now&gt;"));
    }

    #[test]
    fn plain_text_folds_only_a_trailing_quote_with_a_body() {
        let labels = Some(QuoteLabels {
            show: "Show quoted text",
            hide: "Hide quoted text",
        });
        let folded = plain_text_html(
            "Thanks!\n\nOn 2026-11-02 09:30, A wrote:\n> old\n> older",
            labels,
        );
        assert!(
            folded.contains("<details class=\"catmail-quote-fold\">"),
            "{folded}"
        );
        assert!(folded.contains("Thanks!\n\n</pre>"), "{folded}");
        assert!(
            folded.contains("On 2026-11-02 09:30, A wrote:\n&gt; old\n&gt; older"),
            "{folded}"
        );
        // No body before the quote (a forward) and text after the quote stay unfolded.
        let forward = plain_text_html("On 2026-11-02 09:30, A wrote:\n> old", labels);
        assert!(!forward.contains("<details"), "{forward}");
        let inline = plain_text_html(
            "Hi\nOn 2026-11-02 09:30, A wrote:\n> old\nreply after",
            labels,
        );
        assert!(!inline.contains("<details"), "{inline}");
        // Without labels the old single-pre output is preserved.
        assert_eq!(
            plain_text_html("body\n> old", None),
            "<pre style=\"white-space: pre-wrap; font-family: inherit; margin: 0\">body\n&gt; old</pre>"
        );
    }

    #[test]
    fn folded_markup_survives_the_sanitizer() {
        let html = sanitize_html(
            r#"<details class="catmail-quote-fold"><summary><span class="catmail-quote-show">Show</span><span class="catmail-quote-hide">Hide</span></summary><blockquote><p>Old</p></blockquote></details>"#,
        );
        assert!(
            html.contains("<details class=\"catmail-quote-fold\">"),
            "{html}"
        );
        assert!(html.contains("<summary>"), "{html}");
        assert!(
            html.contains("<span class=\"catmail-quote-show\">"),
            "{html}"
        );
    }
}

//! One Markdown document becomes one batch. No filesystem or store access.
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub fn fingerprint(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(result, "{b:02x}").unwrap();
    }
    result
}

pub fn fragment(source: &str, doc: &str) -> Result<Value, &'static str> {
    let key = format!("md:{}", fingerprint(source.as_bytes()));
    let mut edits = Vec::new();
    let mut headings: Vec<(usize, String)> = Vec::new();
    let mut depth = 0;
    let mut context_bytes = 0usize;
    let mut content_since_heading = true;
    let mut add = |headings: &[(usize, String)], body: &str| -> Result<(), &'static str> {
        let len = headings.iter().map(|(_, h)| h.len() + 3).sum::<usize>() + body.len();
        context_bytes = context_bytes.saturating_add(len);
        // Bound allocations even for inputs made up of tiny paragraphs.
        // Every generated memory contains at least two copies of the key.
        if context_bytes + (edits.len() + 1) * 2 * key.len() > MAX_BATCH {
            return Err("batch_too_large");
        }
        let mut text = headings
            .iter()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join(" > ");
        if !text.is_empty() && !body.is_empty() {
            text.push_str("\n\n")
        }
        text.push_str(body);
        if !text.trim().is_empty() {
            let index = edits.len();
            edits.push(json!({"op":"add","id":format!("{key}:{index}"),"text":text,"source":key}));
        }
        Ok(())
    };
    // Enable metadata only at the start. Later thematic breaks belong to Markdown.
    let mut doc = doc;
    if doc.starts_with("---")
        && let Some((Event::Start(Tag::MetadataBlock(_)), range)) =
            Parser::new_ext(doc, Options::ENABLE_YAML_STYLE_METADATA_BLOCKS)
                .into_offset_iter()
                .next()
    {
        add(&[], doc[range.clone()].trim_end())?;
        doc = &doc[range.end..];
    }
    let mut events =
        Parser::new_ext(doc, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS).into_offset_iter();
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => {
                let mut label = String::new();
                for (part, _) in events.by_ref() {
                    match part {
                        Event::Text(s) | Event::Code(s) => label.push_str(&s),
                        Event::End(pulldown_cmark::TagEnd::Heading(_)) => break,
                        _ => {}
                    }
                }
                let level = level as usize;
                if !content_since_heading && headings.last().is_some_and(|(prev, _)| *prev >= level)
                {
                    add(&headings, "")?;
                }
                headings.retain(|(prev, _)| *prev < level);
                headings.push((level, label));
                content_since_heading = false;
            }
            Event::Start(_) => {
                if depth == 0 {
                    add(&headings, doc[range].trim_end())?;
                    content_since_heading = true;
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            Event::Rule => {}
            _ => {}
        }
    }
    if !content_since_heading {
        add(&headings, "")?;
    }
    if edits.is_empty() {
        return Err("empty_document");
    }
    let n = edits.len();
    for i in 1..n {
        edits.push(json!({"op":"link","id":format!("{key}:next:{i}"),"from":format!("{key}:{}",i-1),"to":format!("{key}:{i}"),"kind":"next","source":key}));
    }
    Ok(json!({"key":key,"changes":edits}))
}

pub const MAX_BATCH: usize = 16 * 1024 * 1024;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn front_matter_is_one_block_and_never_a_heading() {
        let input = "---\nkind: recipe\nyear: 2030\n---\n\nMix gently.\n\n# Notes\n\nChill.";
        let batch = fragment("sample", input).unwrap();
        let edits = &batch["changes"];
        assert_eq!(edits[0]["text"], "---\nkind: recipe\nyear: 2030\n---");
        assert_eq!(edits[1]["text"], "Mix gently.");
        assert_eq!(edits[2]["text"], "Notes\n\nChill.");
        let body = "Title\n---\n\nBefore\n\n---\n\nAfter\n\n---\n";
        let batch = fragment("body", body).unwrap();
        assert_eq!(batch["changes"][1]["text"], "Title\n\nAfter");
    }
    #[test]
    fn preserves_blocks_context_and_order() {
        let doc = "# Studio\n\n## Paper\n\nFirst.\n\nSecond.\n\n```md\n# Literal\n\ncode\n```\n\n## Paint\n\n- red\n- blue\n";
        let batch = fragment("studio", doc).unwrap();
        let edits = batch["changes"].as_array().unwrap();
        assert_eq!(edits.len(), 7);
        assert_eq!(edits[0]["text"], "Studio > Paper\n\nFirst.");
        assert_eq!(edits[1]["text"], "Studio > Paper\n\nSecond.");
        assert!(
            edits[2]["text"]
                .as_str()
                .unwrap()
                .contains("# Literal\n\ncode")
        );
        assert_eq!(edits[3]["text"], "Studio > Paint\n\n- red\n- blue");
        assert_eq!(edits[4]["from"], edits[0]["id"]);
        assert_eq!(edits[4]["to"], edits[1]["id"]);
        assert_eq!(edits[4]["kind"], "next");
        assert_eq!(edits[6]["to"], edits[3]["id"]);
    }
    #[test]
    fn deterministic_distinct_ids_and_opaque_sources() {
        let batch = fragment("one.md", "Same\n\nSame").unwrap();
        assert_eq!(batch, fragment("one.md", "Same\n\nSame").unwrap());
        assert_ne!(batch, fragment("two.md", "Same\n\nSame").unwrap());
        assert_ne!(batch["changes"][0]["id"], batch["changes"][1]["id"]);
        assert!(!batch.to_string().contains("one.md"));
        assert!(fragment("empty", " \n").is_err());
    }
}

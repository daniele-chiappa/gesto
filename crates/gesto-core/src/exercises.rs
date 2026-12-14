//! The exercise library: notes ready to open or copy (`library/` in the
//! repository, CC0), each a note `type: gesto` with one block.

use serde::{Deserialize, Serialize};

use crate::spec;

include!(concat!(env!("OUT_DIR"), "/exercises.rs"));

/// What the catalogue says of a library exercise.
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub name: &'static str,
    pub title: String,
    pub tags: Vec<String>,
    /// The kinds of equipment it uses.
    pub equipment: Vec<String>,
    /// The note's first sentence after its heading.
    pub summary: String,
}

#[derive(Deserialize, Default)]
struct Front {
    title: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

/// The note of a library exercise.
pub fn note(name: &str) -> Option<&'static str> {
    NOTES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// The library, by name.
pub fn index() -> Vec<Entry> {
    NOTES.iter().map(|(name, text)| entry(name, text)).collect()
}

fn entry(name: &'static str, text: &str) -> Entry {
    let (front, body) = split_front(text);
    let front: Front = front.and_then(|f| serde_saphyr::from_str(f).ok()).unwrap_or_default();
    let mut equipment: Vec<String> = Vec::new();
    if let Some(ex) = spec::block_of_note(text).and_then(|y| spec::parse(&y).ok()) {
        for e in &ex.equipment {
            if !equipment.contains(&e.kind) {
                equipment.push(e.kind.clone());
            }
        }
        if ex.contacts.values().any(|t| t == "mat") && !equipment.iter().any(|k| k == "mat") {
            equipment.push("mat".into());
        }
    }
    Entry {
        name,
        title: front.title.unwrap_or_else(|| name.to_string()),
        tags: front.tags,
        equipment,
        summary: summary(body),
    }
}

/// The frontmatter's YAML, if the note opens with one, and the rest.
fn split_front(text: &str) -> (Option<&str>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, text);
    };
    match rest.find("\n---\n") {
        Some(end) => (Some(&rest[..end]), &rest[end + 5..]),
        None => (None, text),
    }
}

/// The first sentence of the first paragraph of text after the heading.
fn summary(body: &str) -> String {
    let para: Vec<&str> = body
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty() && !p.starts_with('#') && !p.starts_with('!') && !p.starts_with("```"))
        .take(1)
        .flat_map(|p| p.lines())
        .collect();
    let text = para.join(" ");
    match text.find(". ") {
        Some(i) => text[..=i].to_string(),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_have_a_title_and_a_block() {
        for (name, text) in NOTES {
            let e = entry(name, text);
            assert!(!e.title.is_empty() && e.title != *name, "{name}: no title");
            assert!(!e.summary.is_empty(), "{name}: no text");
            let yaml = spec::block_of_note(text).unwrap_or_else(|| panic!("{name}: no block"));
            spec::parse(&yaml).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(text.contains("type: gesto"), "{name}");
            assert!(!text.contains("/vault-files/"), "{name}: a vault's picture");
        }
    }

    #[test]
    fn the_front_and_the_summary() {
        let e = entry(
            "x",
            "---\ntype: gesto\ntitle: Ponte\ntags: [esercizio, forza]\n---\n\n# Ponte\n\nSupino. Poi su.\n\n```gesto\nposes: {a: {}}\nphases: [{hold: a}]\ncontacts: {back: mat}\n```\n",
        );
        assert_eq!(e.title, "Ponte");
        assert_eq!(e.tags, ["esercizio", "forza"]);
        assert_eq!(e.summary, "Supino.");
        assert_eq!(e.equipment, ["mat"]);
    }
}

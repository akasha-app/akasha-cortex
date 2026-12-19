//! Stable graph vocabulary shared by independent policies.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Graph {
    pub version: i64,
    pub entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub rev: i64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(flatten)]
    pub data: Data,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Data {
    Memory {
        text: String,
    },
    Link {
        from: String,
        to: String,
        kind: String,
        weight: f64,
    },
}

impl Graph {
    pub fn restrict(&mut self, scope: &std::collections::BTreeSet<String>) {
        self.entries.retain(|_, e| {
            e.source.as_ref().is_some_and(|s| scope.contains(s))
                || e.sources.iter().any(|s| scope.contains(s))
        });
    }
    pub fn incident(&self, id: &str) -> impl Iterator<Item = (&str, &Entry)> {
        self.entries
            .iter()
            .filter_map(move |(key, entry)| match &entry.data {
                Data::Link { from, to, .. } if from == id || to == id => {
                    Some((key.as_str(), entry))
                }
                _ => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incident_links_include_both_directions_once() {
        let mut g = Graph::default();
        for (id, from, to) in [
            ("a", "x", "y"),
            ("b", "y", "x"),
            ("c", "x", "x"),
            ("d", "y", "z"),
        ] {
            g.entries.insert(
                id.into(),
                Entry {
                    sources: vec![],
                    pinned: false,
                    rev: 1,
                    source: None,
                    data: Data::Link {
                        from: from.into(),
                        to: to.into(),
                        kind: "related".into(),
                        weight: 1.,
                    },
                },
            );
        }
        assert_eq!(
            g.incident("x").map(|(id, _)| id).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
    }
}

//! Pure batch validation. Persistence and conflict detection live in the store.
use akasha_cortex_graph::{Data, Entry, Graph};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub key: Option<String>,
    pub base: Option<i64>,
    /// The record the batch is for. The caller knows which one is its own.
    pub record: Option<String>,
    pub changes: Vec<Change>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Add {
        id: String,
        text: String,
        source: Option<String>,
        pinned: Option<bool>,
    },
    Replace {
        id: String,
        text: String,
        source: Option<String>,
        pinned: Option<bool>,
    },
    Link {
        id: String,
        from: String,
        to: String,
        kind: Option<String>,
        weight: Option<f64>,
        source: Option<String>,
    },
    Weight {
        id: String,
        weight: f64,
    },
    Pin {
        id: String,
        pinned: bool,
    },
    Reword {
        id: String,
        text: String,
    },
    Merge {
        id: String,
        into: String,
    },
    Remove {
        id: String,
    },
}

impl Change {
    fn id(&self) -> &str {
        match self {
            Self::Add { id, .. }
            | Self::Replace { id, .. }
            | Self::Link { id, .. }
            | Self::Weight { id, .. }
            | Self::Pin { id, .. }
            | Self::Reword { id, .. }
            | Self::Merge { id, .. }
            | Self::Remove { id } => id,
        }
    }
}

impl Batch {
    /// Every ID the batch names, changed or only referred to.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.changes.iter().flat_map(|change| {
            let ends = match change {
                Change::Link { from, to, .. } => [Some(from), Some(to)],
                Change::Merge { into, .. } => [Some(into), None],
                _ => [None, None],
            };
            std::iter::once(change.id()).chain(ends.into_iter().flatten().map(String::as_str))
        })
    }

    /// Each retired duplicate with the memory that stands for it, in order.
    pub fn merges(&self) -> Vec<(String, String)> {
        self.changes
            .iter()
            .filter_map(|change| match change {
                Change::Merge { id, into } => Some((id.clone(), into.clone())),
                _ => None,
            })
            .collect()
    }
}

fn checked_weight(weight: f64) -> Result<f64, &'static str> {
    if !(0.0..=1.0).contains(&weight) {
        return Err("invalid_weight");
    }
    Ok(weight)
}

fn retire_links(
    g: &mut Graph,
    id: &str,
    rev: i64,
    retired: &mut BTreeSet<String>,
) -> Result<(), &'static str> {
    for (key, link) in g.entries.extract_if(
        ..,
        |_, e| matches!(&e.data, Data::Link {from,to,..} if from == id || to == id),
    ) {
        if link.rev == rev {
            return Err("conflicting_changes");
        }
        retired.insert(key);
    }
    Ok(())
}

fn memory<'a>(g: &'a mut Graph, id: &str) -> Result<&'a mut Entry, &'static str> {
    g.entries
        .get_mut(id)
        .filter(|e| matches!(e.data, Data::Memory { .. }))
        .ok_or("missing_memory")
}

/// Let an entry that stands for two be found from the sources of both.
fn take_sources(kept: &mut Entry, other: &Entry) {
    let all: BTreeSet<String> = [&*kept, other]
        .into_iter()
        .flat_map(|e| e.source.iter().chain(&e.sources))
        .cloned()
        .collect();
    if kept.source.is_none() {
        kept.source.clone_from(&other.source);
    }
    kept.sources = if all.len() > 1 {
        all.into_iter().collect()
    } else {
        vec![]
    };
}

/// `edited` names what the batch changes by ID. Links that an earlier merge
/// of the batch moved are not among them, so duplicates can be merged in turn.
fn merge(
    g: &mut Graph,
    id: &str,
    into: &str,
    rev: i64,
    edited: &BTreeSet<String>,
    retired: &mut BTreeSet<String>,
) -> Result<(), &'static str> {
    if id == into {
        return Err("conflicting_changes");
    }
    let duplicate = memory(g, id)?.clone();
    let kept = memory(g, into)?;
    let before = kept.clone();
    kept.pinned |= duplicate.pinned;
    take_sources(kept, &duplicate);
    if *kept != before {
        kept.rev = rev;
    }
    g.entries.remove(id);
    let own: Vec<String> = g.incident(into).map(|(key, _)| key.to_owned()).collect();
    let links: Vec<String> = g.incident(id).map(|(key, _)| key.to_owned()).collect();
    for key in links {
        if edited.contains(&key) {
            return Err("conflicting_changes");
        }
        let Some(mut link) = g.entries.remove(&key) else {
            continue;
        };
        let Data::Link {
            from,
            to,
            kind,
            weight,
        } = &mut link.data
        else {
            unreachable!()
        };
        for end in [&mut *from, &mut *to] {
            if end == id {
                into.clone_into(end);
            }
        }
        // `next` is the order of blocks in a document, which the memory that
        // stays has no place in.
        if from == to || kind == "next" {
            retired.insert(key);
            continue;
        }
        let equal: Vec<(&String, f64)> = own
            .iter()
            .filter_map(|key| match &g.entries.get(key)?.data {
                Data::Link {
                    from: f,
                    to: t,
                    kind: k,
                    weight,
                } if (f, t, k) == (&*from, &*to, &*kind) => Some((key, *weight)),
                _ => None,
            })
            .collect();
        let strongest = equal.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((stronger, _)) = strongest.filter(|(_, own)| own >= weight) {
            let kept = g.entries.get_mut(*stronger).unwrap();
            let before = kept.clone();
            take_sources(kept, &link);
            if *kept != before {
                kept.rev = rev;
            }
            retired.insert(key);
            continue;
        }
        for (weaker, _) in equal {
            if edited.contains(weaker) {
                return Err("conflicting_changes");
            }
            take_sources(&mut link, &g.entries.remove(weaker).unwrap());
            retired.insert(weaker.clone());
        }
        link.rev = rev;
        g.entries.insert(key, link);
    }
    Ok(())
}

pub fn prepare(mut g: Graph, batch: Batch) -> Result<Graph, &'static str> {
    if batch.changes.is_empty() {
        return Err("empty_batch");
    }
    if batch.base.is_some_and(|v| v != g.version) {
        return Err("stale_version");
    }
    let mut retired = BTreeSet::new();
    let rev = g.version.checked_add(1).ok_or("version_exhausted")?;
    let mut touched = BTreeSet::new();
    for change in batch.changes {
        let id = change.id();
        if id.trim().is_empty() || !touched.insert(id.to_owned()) {
            return Err("invalid_id");
        }
        if matches!(change, Change::Add { .. } | Change::Link { .. }) {
            if g.entries.contains_key(id) || retired.contains(id) {
                return Err("duplicate_id");
            }
        } else if batch.base.is_none() {
            return Err("base_required");
        }
        let adding = matches!(change, Change::Add { .. });
        let mut pin = false;
        let (id, data, source) = match change {
            Change::Add {
                id,
                text,
                source,
                pinned,
            }
            | Change::Replace {
                id,
                text,
                source,
                pinned,
            } => {
                if text.trim().is_empty() {
                    return Err("empty_text");
                }
                if !adding {
                    if !matches!(
                        g.entries.get(&id).map(|e| &e.data),
                        Some(Data::Memory { .. })
                    ) {
                        return Err("missing_memory");
                    }
                    retire_links(&mut g, &id, rev, &mut retired)?;
                }
                // A correction that says nothing about the pin keeps it: a
                // rule must not drop out of every session by being reworded.
                pin = pinned.unwrap_or_else(|| g.entries.get(&id).is_some_and(|e| e.pinned));
                (id, Data::Memory { text }, source)
            }
            Change::Link {
                id,
                from,
                to,
                kind,
                weight,
                source,
            } => {
                for key in [&from, &to] {
                    if !matches!(
                        g.entries.get(key).map(|e| &e.data),
                        Some(Data::Memory { .. })
                    ) {
                        return Err("missing_endpoint");
                    }
                }
                (
                    id,
                    Data::Link {
                        from,
                        to,
                        kind: kind.unwrap_or_else(|| "related".into()),
                        weight: checked_weight(weight.unwrap_or(1.))?,
                    },
                    source,
                )
            }
            Change::Weight { id, weight } => {
                let entry = g.entries.get_mut(&id).ok_or("missing_link")?;
                let Data::Link {
                    weight: current, ..
                } = &mut entry.data
                else {
                    return Err("missing_link");
                };
                *current = checked_weight(weight)?;
                entry.rev = rev;
                continue;
            }
            Change::Pin { id, pinned } => {
                let entry = memory(&mut g, &id)?;
                entry.pinned = pinned;
                entry.rev = rev;
                continue;
            }
            Change::Reword { id, text } => {
                if text.trim().is_empty() {
                    return Err("empty_text");
                }
                let entry = memory(&mut g, &id)?;
                entry.data = Data::Memory { text };
                entry.rev = rev;
                continue;
            }
            Change::Merge { id, into } => {
                merge(&mut g, &id, &into, rev, &touched, &mut retired)?;
                continue;
            }
            Change::Remove { id } => {
                g.entries.remove(&id).ok_or("missing_entry")?;
                retire_links(&mut g, &id, rev, &mut retired)?;
                continue;
            }
        };
        g.entries.insert(
            id,
            Entry {
                rev,
                source,
                data,
                sources: vec![],
                pinned: pin,
            },
        );
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn change(g: &Graph, s: &str) -> Result<Graph, &'static str> {
        prepare(g.clone(), serde_json::from_str(s).unwrap())
    }
    const CREATE: &str = r#"{"changes":[
 {"op":"add","id":"a","text":"Frost"},
 {"op":"add","id":"b","text":"Paper"},
 {"op":"link","id":"ab","from":"a","to":"b"},
 {"op":"link","id":"ba","from":"b","to":"a","weight":0.3}
]}"#;
    #[test]
    fn no_partial_changes_or_dangling_links() {
        let g = Graph::default();
        assert_eq!(
            change(
                &g,
                r#"{"changes":[{"op":"add","id":"a","text":"Ink"},{"op":"link","id":"ab","from":"a","to":"b"}]}"#
            ),
            Err("missing_endpoint")
        );
        assert!(g.entries.is_empty());
    }
    #[test]
    fn replacing_an_endpoint_retires_old_links() {
        let mut g = change(&Graph::default(), CREATE).unwrap();
        g.version = 1;
        assert_eq!(
            change(&g, r#"{"base":0,"changes":[{"op":"remove","id":"a"}]}"#),
            Err("stale_version")
        );
        let next = change(
            &g,
            r#"{"base":1,"changes":[{"op":"replace","id":"a","text":"Spring"}]}"#,
        )
        .unwrap();
        assert_eq!(
            change(
                &g,
                r#"{"base":1,"changes":[{"op":"replace","id":"a","text":"Spring"},{"op":"add","id":"ab","text":"New"}]}"#
            ),
            Err("duplicate_id")
        );
        assert_eq!(next.entries.len(), 2);
        assert_eq!(next.entries["a"].rev, 2);
        assert_eq!(next.entries["b"].rev, 1);
    }
    #[test]
    fn change_weight_without_editing_the_memory() {
        let mut g = change(&Graph::default(), CREATE).unwrap();
        g.version = 1;
        let snapshot = g.clone();
        let address = snapshot.entries.keys().next().unwrap().as_ptr();
        let next = prepare(
            snapshot,
            serde_json::from_str(
                r#"{"base":1,"changes":[{"op":"weight","id":"ba","weight":0.8}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(matches!(
            next.entries["ba"].data,
            Data::Link { weight: 0.8, .. }
        ));
        assert_eq!(next.entries.keys().next().unwrap().as_ptr(), address);
        assert_eq!(next.entries["b"], g.entries["b"]);
        assert_eq!(
            change(
                &g,
                r#"{"base":1,"changes":[{"op":"weight","id":"ba","weight":-1}]}"#
            ),
            Err("invalid_weight")
        );
    }
}

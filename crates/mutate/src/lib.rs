//! Pure batch validation. Persistence and conflict detection live in the store.
use akasha_cortex_graph::{Data, Entry, Graph};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub key: Option<String>,
    pub base: Option<i64>,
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

fn merge(
    g: &mut Graph,
    id: &str,
    into: &str,
    rev: i64,
    retired: &mut BTreeSet<String>,
) -> Result<(), &'static str> {
    if id == into {
        return Err("conflicting_changes");
    }
    let pinned = memory(g, id)?.pinned;
    let kept = memory(g, into)?;
    if pinned && !kept.pinned {
        kept.pinned = true;
        kept.rev = rev;
    }
    let own: Vec<String> = g.incident(into).map(|(key, _)| key.to_owned()).collect();
    let links: Vec<(String, Entry)> = g
        .incident(id)
        .map(|(key, link)| (key.to_owned(), link.clone()))
        .collect();
    retire_links(g, id, rev, retired)?;
    g.entries.remove(id);
    for (key, mut link) in links {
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
        if equal.iter().any(|(_, own)| own >= weight) {
            continue;
        }
        for (weaker, _) in equal {
            if g.entries[weaker].rev == rev {
                return Err("conflicting_changes");
            }
            g.entries.remove(weaker);
            retired.insert(weaker.clone());
        }
        link.rev = rev;
        retired.remove(&key);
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
        let id = match &change {
            Change::Add { id, .. }
            | Change::Replace { id, .. }
            | Change::Link { id, .. }
            | Change::Weight { id, .. }
            | Change::Pin { id, .. }
            | Change::Reword { id, .. }
            | Change::Merge { id, .. }
            | Change::Remove { id } => id,
        };
        if id.trim().is_empty() || !touched.insert(id.clone()) {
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
                merge(&mut g, &id, &into, rev, &mut retired)?;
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

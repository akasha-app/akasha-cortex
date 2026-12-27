//! Snapshot diagnostics for explicit one-hop navigation. No text leaves the command.
use akasha_cortex_graph::{Data, Graph};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn entropy(p: f64) -> f64 {
    if p > 0. { -p * p.log2() } else { 0. }
}
fn mean(sum: f64, n: usize) -> Option<f64> {
    (n > 0).then_some(sum / n as f64)
}

pub fn measure(g: &Graph) -> Value {
    let mut isolated: BTreeSet<_> = g
        .entries
        .iter()
        .filter_map(|(id, e)| matches!(e.data, Data::Memory { .. }).then_some(id.as_str()))
        .collect();
    let count = isolated.len();
    let mut rows = BTreeMap::<&str, BTreeMap<&str, f64>>::new();
    for e in g.entries.values() {
        if let Data::Link {
            from,
            to,
            weight,
            kind,
        } = &e.data
            && from != to
            && *weight > 0.
            && kind != "next"
            && g.entries.contains_key(from)
            && g.entries.contains_key(to)
        {
            isolated.remove(from.as_str());
            isolated.remove(to.as_str());
            let w = rows.entry(from).or_default().entry(to).or_default();
            *w = w.max(*weight);
        }
    }
    let active = rows.len();
    let mut mass = BTreeMap::<&str, f64>::new();
    let mut pairs = 0;
    let mut branching = 0;
    let (mut disparity, mut concentration, mut weight, mut noise) = (0., 0., 0., 0.);
    for row in rows.values() {
        let k = row.len();
        pairs += k;
        let total = row.values().sum::<f64>();
        weight += total;
        let mut y = 0.;
        for (&to, w) in row {
            let p = w / total;
            *mass.entry(to).or_default() += p;
            noise += entropy(p);
            y += p * p;
        }
        if k > 1 {
            branching += 1;
            disparity += y;
            concentration += ((k as f64 * y - 1.) / (k - 1) as f64).clamp(0., 1.);
        }
    }
    let output = mass
        .values()
        .map(|m| entropy(m / active as f64))
        .sum::<f64>();
    let peak = mass.values().copied().fold(0., f64::max);
    let bits = (active >= 2).then(|| (output - noise / active as f64).max(0.));
    json!({"version":g.version,"memories":count,"pairs":pairs,"isolated":isolated.len(),
"no_outgoing":count-active,"single":active-branching,"branching":branching,
"mean_weight":mean(weight,pairs),"mean_disparity":mean(disparity,branching),
"mean_concentration":mean(concentration,branching),"max_destination_share":mean(peak,active),
"destination_bits":(active>0).then_some(output),"mean_row_bits":mean(noise,active),"effective_bits":bits})
}

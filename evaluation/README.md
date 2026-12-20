# A fictional year of association tests

See the [50-view discovery comparison](explore/README.md) and its
[Japanese and English follow-up](bilingual/README.md) with the initial graph held fixed.

What should come to mind alongside a known memory? The primary outcome
is the mean nDCG at five over 32 fixed starting memories. We also count
how often a specific misleading alternative appears. This is an authored
test of evidence retrieval. It does not score a final decision.

## Frozen inputs

[year.md](year.md) contains 128 shuffled English paragraphs from a fictional
studio year. [cases.json](cases.json) assigns zero-based paragraph numbers
to four roles, with four cases per group. The groups cover direct links,
bridges, cross-topic constraints, preference changes, exceptions,
identity collisions, repeated experiences and expired instructions.
Each block appears in one case only. The timestamps are part of the text.
Every observation is available at evaluation time. There is no simulation
of online arrival or permission enforcement.

For each case, send the full anchor text as a cue and exclude its ID from
the result. The anchor can still seed graph expansion. The decision
memory earns grade 3, the supporting context earns 2 and all other IDs
earn zero. The foil is a plausible but inapplicable alternative.
For example, ink for another model could cause a purchase error.
A foil can also help explain an exception, so its presence alone is
insufficient evidence of a bad decision.

- **nDCG@5** divides the sum of (2^grade − 1) / log2(rank + 1) by the ideal
  sum for grades 3 and 2 at ranks one and two. Average over cases.
- **Recall@5** is the fraction of the two relevant IDs found. **MRR@5**
  uses the first of either ID and assigns zero to a miss.
- **decisions** and **foils** count cases with the corresponding ID in
  the top five. **coverage** counts distinct returned IDs divided by 128.
  Report these separately. Changes in coverage have no preferred direction.

The experiment withholds all case relations. The runner makes one memory of
each paragraph and assigns short IDs in their order, without links. This removes
order as a shortcut and leaves a fixed set of targets for scoring.
Unjudged useful memories receive zero. Labels are subjective and were
authored together with the corpus. The pattern cases measure access to
examples, not whether a model can derive a sound generalization.

The recorded runs called lexical started from links that Cortex suggested when
it imported a document, up to v0.4.0. Later versions import nothing and start
without links. Check out v0.4.0 to replay `trace.jsonl` and `continuation.jsonl` or to
start a new run from such links. The commands for them below are those of that
version, with `AKASHA_DATA` in place of `AKASHA_DIR`.

## Prepare independent stores

Run from the repository root with Bash. Keep both directories private.
Use a fresh directory per run. The score binary embeds the answer key.
Give the reviewer only the blind directory and the instructions there.
Use separate agents without shared task context. This is procedural
blinding, not a filesystem security boundary.

```sh
set -eu
cargo build --release --locked --bin akasha-cortex --examples
cargo test --locked --test benchmark
cargo test --locked --examples
root=$(mktemp -d)
for side in blind judge; do
  mkdir "$root/$side"
  cp target/release/akasha-cortex target/release/examples/round "$root/$side/"
  (cd "$root/$side" && AKASHA_DIR="$PWD/data" ./round init) < evaluation/year.md
done
cp evaluation/blind.md skills/akasha-cortex-dream/SKILL.md "$root/blind/"
cp target/release/examples/score "$root/judge/"
(cd "$root/judge" && AKASHA_DIR="$PWD/data" ./score) > "$root/before.jsonl"
```

## Record and score

Follow [blind.md](blind.md) with the external reviewer. Seeds 1 through
100 select neighborhoods with replacement. Ten views share a snapshot,
then one atomic batch changes up to ten routes. A view can be skipped.
The restriction to one edit per view isolates association editing under
a fixed budget. Production dreams can also change fragments. Record
the model, instructions, revision, duration and deviations with each run.

After the tenth batch, replay the trace **once on a fresh judge**.
The command writes that judge's graph. Each output pair compares lexical
retrieval with lexical retrieval plus association expansion. Each includes
case rankings, group means and the number of views. The first pair is the
untouched baseline. Pure lexical rankings should stay fixed.

```sh
(cd "$root/judge" && AKASHA_DIR="$PWD/data" ./score replay) \
  < "$root/blind/trace.jsonl" > "$root/results.jsonl"
test "$(wc -l < "$root/results.jsonl")" -eq 22
```

Repeat with a new judge and the same trace to check deterministic replay.
Rebuild the initial graph with the same binary and input. Link IDs depend
on that initialization. A new model run can choose different edits even
when seeds match. Compare paired case changes across independent traces
before drawing conclusions about the policy. Keep these cases for
development and reserve a separately authored corpus for generalization.

## Replay the reference run without a model

Use the preparation steps above. On a fresh judge, substitute the included
[synthetic trace](trace.jsonl) for the reviewer's output.

```sh
(cd "$root/judge" && AKASHA_DIR="$PWD/data" ./score replay) \
  < evaluation/trace.jsonl > "$root/results.jsonl"
```

A GPT-6.3-Astra reviewer used the blind protocol and the akasha-cortex-dream skill.
The ten batches contain 70 weight edits (52 set to zero) and 21 additions.
The trace contains only synthetic graph operations. Two independent replays
produced identical score files and final graph snapshots. The observations
below describe a single trace, not independent draws from a model.

| Views | Mean nDCG@5 | Recall@5 |  MRR@5 | Decision in five | Foil in five |
| ----: | ----------: | -------: | -----: | ---------------: | -----------: |
|     0 |      0.4095 |   0.6094 | 0.5464 |               16 |           26 |
|    10 |      0.4235 |   0.6094 | 0.5698 |               16 |           26 |
|    50 |      0.5130 |   0.6406 | 0.6896 |               18 |           26 |
|    90 |      0.6004 |   0.6875 | 0.7917 |               22 |           26 |
|   100 |      0.6086 |   0.6719 | 0.8073 |               22 |           26 |

Lexical rankings stayed fixed and matched the initial graph rankings.
Case nDCG rose in 16 cases, fell in one and held in 15. Decision memories
ranked first in 5 cases initially and 15 finally. Foils ranked first in
10 and 4 respectively. The trace improved priority more than coverage.

The hamper cue (m25) brought a dietary constraint (m49) from outside
the top five to first place. The same constraint also surfaced fourth
for a silver printing cue (m9), pushing a previous drying failure (m86)
out of the results. A useful route can interfere with another task.
Inspection of individual regressions remains important even when the mean
rises. No final decisions or responses were generated in this experiment.

## Does the lexical run plateau?

The same reviewer continued on the existing graph with seeds 101–200.
On another fresh lexical judge, replay both files as one trajectory.

```sh
cat evaluation/trace.jsonl evaluation/continuation.jsonl | \
  (cd "$root/judge" && AKASHA_DIR="$PWD/data" ./score replay) > "$root/extended.jsonl"
```

| Views | Mean nDCG@5 | Recall@5 |  MRR@5 | Decision in five | Foil in five |
| ----: | ----------: | -------: | -----: | ---------------: | -----------: |
|   100 |      0.6086 |   0.6719 | 0.8073 |               22 |           26 |
|   150 |      0.6772 |   0.7031 | 0.8906 |               24 |           26 |
|   170 |      0.6877 |   0.7188 | 0.9219 |               24 |           26 |
|   200 |      0.6877 |   0.7188 | 0.9219 |               24 |           26 |

Nine case scores improved between 100 and 200, with 23 ties and no
declines at the endpoint. Gains slowed from 0.1991 to 0.0791 over equal
budgets. The last three batches produced no further lift in mean nDCG.
The second hundred views added nine links and changed 61 weights.
Sampling with replacement can revisit previously reviewed neighborhoods.
Three flat batches do not establish convergence.

For a diagnostic control run `./score labeled` on a **separate fresh lexical
judge** with the same data root convention. This writes direct links from
each anchor to the two labeled targets with weights 1 and 0.9, then scores
again. It consumes the answer key. Never give that store to a reviewer.
The resulting nDCG of 0.9724 demonstrates ranking headroom. It is neither
a performance estimate for dreams nor a theoretical upper bound.

## Compare starting graphs

Use a new blind directory and judge for every condition. Replace
`./round init` in the preparation step with `./round init none` or, in the
earlier version, `./round init lexical`. For historical random and hybrid controls, start
with `none` and apply the corresponding frozen batch before replay.
Use `random-initial.jsonl` in place of `hybrid-initial.jsonl` for random.

```sh
(cd "$root/judge" && AKASHA_DIR="$PWD/data" ./akasha-cortex mutate) \
  < evaluation/hybrid-initial.jsonl
```

Run the blind protocol through seed 200 for each condition. Keep the
six-item view, one edit opportunity per view and ten views per batch.
The seeds select identical starting IDs across arms. Candidate memories
can differ as initial links occupy view slots. Use each arm's own recorded
edits. Replaying another arm's choices would miss this effect. Use a model-free build for scoring.

Each supplied trace starts from its matching initial store. Run
`./score replay` in the fresh judge as above. Expect 42 lines per arm,
two per checkpoint including zero. Use the combined trace above for lexical.
The 0.6 crossing is the first observed checkpoint reaching that score.
It was chosen after seeing the first lexical run. The four traces have
one reviewer session each and cannot establish a population effect.

### Initialization time

To separate import cost from review time, emit the fixture once with
`AKASHA_DIR="$PWD/data" ./round batch < year.md` in a prepared directory
with a copy of the document. Time the release binary on this batch with
`./akasha-cortex mutate --connect METHOD`. Random and hybrid timings are historical.
Use a fresh private data root each time. For the cached variant, copy
only the completed synthetic embedding cache into a fresh private cortex
directory before timing. Check the full graph against its reference.
The following medians cover five runs per method, including process
startup and database creation. The corpus contains 128 short paragraphs.
File cache state and machine load were uncontrolled.

| Initialization                 | Median ms | Initial pairs |
| ------------------------------ | --------: | ------------: |
| None                           |       5.4 |             0 |
| Random                         |      11.8 |           256 |
| Lexical                        |       6.5 |           255 |
| Hybrid, empty vector cache     |     770.2 |           256 |
| Hybrid, populated vector cache |     671.5 |           256 |

The cache avoids passage inference. It still incurs encoder startup,
index construction and pair scoring. The difference between these
medians is not a direct measurement of inference time. Avoid extrapolating
the ratio to large stores or long documents.

### Reading the learning curves

Use [none.jsonl](none.jsonl), [random.jsonl](random.jsonl) and
[hybrid.jsonl](hybrid.jsonl) for their respective replay inputs.
The lexical condition retains its original two files. Each recorded
graph and every ranking was checked by replay. Compare the first
crossing of 0.6 alongside the mean of the 21 checkpoint scores. The
latter reflects what a caller would see if it stopped at a uniformly
chosen checkpoint. It includes the initial advantage or penalty.

| Starting links | 0 views |     50 |    100 |    150 |    200 | Mean over checkpoints | First ≥ 0.6 |
| -------------- | ------: | -----: | -----: | -----: | -----: | --------------------: | ----------: |
| None           |  0.4095 | 0.5274 | 0.5807 | 0.6659 | 0.6664 |                0.5743 |         120 |
| Random         |  0.3367 | 0.4415 | 0.4752 | 0.4934 | 0.4939 |                0.4552 |           — |
| Lexical        |  0.4095 | 0.5130 | 0.6086 | 0.6772 | 0.6877 |                0.5850 |          90 |
| Hybrid         |  0.3687 | 0.4816 | 0.5563 | 0.6321 | 0.6356 |                0.5373 |         150 |

The entries are mean nDCG@5 over 32 cases. At 200 views the decision
memory ranked first in 17, 10, 18 and 16 cases respectively. Hybrid
gained 0.2669 from a lower start. It set 87 routes to zero in 163 edits.
These results favor keeping lexical initialization as the default for
this workload. They do not establish that storing lexical routes matters
more than session variation. No semantic query encoder participated in
the scored lookups.

An empty starting graph still gets lexical suggestions at review time.
It has no stored routes to weaken. Its reviewer created 76 links. In
contrast, 134 of 173 random-arm edits set a link to zero. A budget of
one edit per view makes cleaning up a poor guess compete directly with
adding a useful route. Broader edit budgets could change this result.

The agents worked in different sessions and experienced different
terminal delays. Use view counts for the review budget. Setup timings
measure a separate part of the cost. They cannot support a precise
end-to-end break-even time. The English-only corpus and lexical cues
also limit conclusions about multilingual paraphrase search.

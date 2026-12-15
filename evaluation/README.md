# A fictional year of association tests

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

The experiment withholds all case relations. The runner uses the Markdown
fragmenter, assigns short IDs in paragraph order and omits document-order
links. It imports one batch with lexical initialization. This removes
order as a shortcut and leaves a fixed set of targets for scoring.
Unjudged useful memories receive zero. Labels are subjective and were
authored together with the corpus. The pattern cases measure access to
examples, not whether a model can derive a sound generalization.

## Prepare independent stores

Run from the repository root with Bash. Keep both directories private.
Use a fresh directory per run. The score binary embeds the answer key.
Give the reviewer only the blind directory and the instructions there.
Use separate agents without shared task context. This is procedural
blinding, not a filesystem security boundary.

```sh
set -eu
cargo build --release --locked --bin cortex --examples
cargo test --locked --test benchmark
cargo test --locked --examples
root=$(mktemp -d)
for side in blind judge; do
  mkdir "$root/$side"
  cp target/release/cortex target/release/examples/round "$root/$side/"
  (cd "$root/$side" && AKASHA_DATA="$PWD/data" ./round init) < evaluation/year.md
done
cp evaluation/blind.md skills/cortex-dream/SKILL.md "$root/blind/"
cp target/release/examples/score "$root/judge/"
(cd "$root/judge" && AKASHA_DATA="$PWD/data" ./score) > "$root/before.jsonl"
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
(cd "$root/judge" && AKASHA_DATA="$PWD/data" ./score replay) \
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
(cd "$root/judge" && AKASHA_DATA="$PWD/data" ./score replay) \
  < evaluation/trace.jsonl > "$root/results.jsonl"
```

A GPT-6.3-Astra reviewer used the blind protocol and the cortex-dream skill.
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
  (cd "$root/judge" && AKASHA_DATA="$PWD/data" ./score replay) > "$root/extended.jsonl"
```

| Views | Mean nDCG@5 | Recall@5 | MRR@5 | Decision in five | Foil in five |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.6086 | 0.6719 | 0.8073 | 22 | 26 |
| 150 | 0.6772 | 0.7031 | 0.8906 | 24 | 26 |
| 170 | 0.6877 | 0.7188 | 0.9219 | 24 | 26 |
| 200 | 0.6877 | 0.7188 | 0.9219 | 24 | 26 |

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

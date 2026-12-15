# Bilingual discovery benchmark

See the [standalone encoder comparison](embeddings.md) for a matched
translation, paraphrase and association test without dreams.

The [128 fictional memories](memories.md) are split evenly between
Japanese and English. The [answer key](cases.json) contains eight tasks
in each direction from the cue to the decision-changing memory. Within
each of eight topics there is one task per direction. Supporting context
uses the language of the cue. The misleading alternative uses the
language of the decision memory. This makes a same-language context hit
possible even when the cross-language decision is missing.

The examples cover repairs, travel, preferences, accessibility, creative
work, purchases and deliveries. Some decisions depend on relative time
or superseded instructions. Others depend on the identity of a person,
a location, a model variant or an exception. No shared month prefix
identifies the task. The dataset changes both content and language, so
differences from the [original English trial](../explore/README.md)
cannot be attributed to language alone.

## Protocol

Keep the original paragraph slots, seeds 1–50, six-item views and ten-view
batches. Start each run on the unlinked graph. The 41 distinct starting
memories include at least one endpoint of 20 decision pairs (4 Japanese,
6 English and 5 in each cross-language direction). A direct association
requires one endpoint as the start and the other as a visible candidate.
Each condition uses a separate GPT-6.3-Astra reviewer with the same
[blind instructions](../blind.md), shortened to 50 views. No earlier
trace was reused. Neither training nor cloud inference is performed by
Cortex. The reviewer is external.

Preparation uses the [same six methods](../explore/README.md). Use
`memories.md` in place of `year.md` with `./round init none`. Prepare a
ranking plan in the blind directory only. Keep the score binary, this
report and all labels out of that directory. Lexical ranking uses the
existing tokenizer, including character bigrams for Japanese. No new
language-specific analyzer was enabled. The dense methods compare local
E5 passage vectors. All arms score the same lexical graph retrieval.
The evaluation measures the effect of discovery on stored links, not
the quality of a dense query encoder.

### Replay without a model

Run from the repository root in Bash. Each iteration uses a fresh judge.
The records contain only changes to fictional links. A judge reads the
fixed answer key embedded in the binary. The original English corpus
remains the default when the flag is omitted.

```sh
set -eu
cargo build --locked --release --bin cortex --examples
root=$(mktemp -d)
for arm in A B C D E F; do
  mkdir "$root/$arm"
  cp target/release/cortex target/release/examples/{round,score} "$root/$arm/"
  (cd "$root/$arm" && AKASHA_DATA="$PWD/data" ./round init none) \
    < evaluation/bilingual/memories.md
  (cd "$root/$arm" && AKASHA_DATA="$PWD/data" ./score --bilingual replay) \
    < "evaluation/bilingual/$arm.jsonl" > "$root/$arm.scores"
  test "$(wc -l < "$root/$arm.scores")" -eq 12
done
```

Each output pair gives lexical control and graph scores. The directions
field reports case count, mean nDCG@5 and decision hits in the top five.
The [scoring rules](../README.md#frozen-inputs) are unchanged.

## Results

The numbered columns give mean nDCG@5 after each ten-view batch.
Recall@5 covers both the decision and the supporting context. The last
two columns count cases retrieving the decision itself among five
results, split by whether the languages match. Each has 16 cases.

| Method                          |      0 |     10 |     20 |     30 |     40 |     50 | Recall@5 | Same | Cross |
| ------------------------------- | -----: | -----: | -----: | -----: | -----: | -----: | -------: | ---: | ----: |
| [A Random](A.jsonl)             | 0.2936 | 0.2936 | 0.3182 | 0.3196 | 0.3326 | 0.3533 |   0.4219 |    8 |     2 |
| [B Lexical](B.jsonl)            | 0.2936 | 0.3249 | 0.3270 | 0.3509 | 0.3639 | 0.3846 |   0.4531 |   12 |     0 |
| [C Dense](C.jsonl)              | 0.2936 | 0.3148 | 0.3274 | 0.3618 | 0.3723 | 0.3829 |   0.5000 |   10 |     0 |
| [D Fused](D.jsonl)              | 0.2936 | 0.3249 | 0.3324 | 0.3741 | 0.3871 | 0.3871 |   0.4688 |   11 |     0 |
| [E Lexical and random](E.jsonl) | 0.2936 | 0.3143 | 0.3165 | 0.3403 | 0.3533 | 0.3740 |   0.4375 |   11 |     0 |
| [F Fused and random](F.jsonl)   | 0.2936 | 0.3249 | 0.3376 | 0.3719 | 0.3850 | 0.3850 |   0.4688 |   11 |     0 |

D narrowly led the ranking measure. B returned the most decision memories
overall. C retrieved the most labeled items including context. A context
hit can raise Recall@5 even if the decision is missing. In particular,
none of B through F retrieved a cross-language decision in the top five.
Random discovery found one in each direction, including a Japanese
question about an art class and the English notice changing its weekday.

### Where did the cross-language targets disappear?

Reconstruct each pre-edit view on a fresh judge by installing the same
prepared plan and running `./round START` before applying the corresponding
trace line with `./cortex mutate`. Skip empty changes. Count every neighbor
slot, including revisits and displayed links. A decision pair is exposed
when either endpoint is the starting item and the other appears beside it.

| Arm | Other-language slots / all slots | Distinct decision pairs exposed | Cross-language pairs exposed | Edits |
| --- | -------------------------------: | ------------------------------: | ---------------------------: | ----: |
| A   |                        119 / 250 |                               3 |                            2 |     5 |
| B   |                          0 / 244 |                               6 |                            0 |    19 |
| C   |                          2 / 250 |                               3 |                            0 |    21 |
| D   |                          0 / 250 |                               5 |                            0 |    21 |
| E   |                         25 / 248 |                               6 |                            0 |    18 |
| F   |                         25 / 250 |                               5 |                            0 |    21 |

For the ten cross-language pairs reachable from these starts, look up
the other endpoint in C's full prepared ranking after excluding the start.
Take the best rank across eligible starts for each pair. The sorted ranks
were 8, 12, 26, 64, 64, 67, 69, 69, 73 and 82. Restricting that same
ranking to the opposite language puts four targets first and six within
five. This is a post hoc diagnostic on known pairs. It does not measure
the cost of displacing another candidate or the result of a new dream.
A follow-up could reserve one of the five slots for an opposite-language
neighbor. Some bridge tasks require context beyond the two endpoints.

Plan generation took about 14 ms for B and 770–823 ms for C, D and F
on fresh local caches, measured once per arm. Timings exclude corpus
import and reviewer work. All arms used identical start IDs and an
unchanged lexical control. Batch-by-batch reconstruction and a separate
score replay produced matching final graph snapshots in every arm.
The small differences between B, C, D and F do not establish a stable
ordering from one trial per method.

## INT8 follow-up with paired review

Use the [INT8 E5 export](embeddings.md#eight-bit-model-comparison) with
default prefixes and no custom settings. Build the examples with
`--features local-search`. On two fresh unlinked imports run
`./round prepare dense > views.json` and
`./round prepare centered > views.json`, respectively. The former uses
the normal passage encoder for all candidates. The latter uses query
prefixes on both sides and subtracts the corpus mean for each language
before renormalization. ASCII separates languages only in this fixture.
The comparison changes both preprocessing choices together. Neither
method changes the scoring query. These are prepared neighborhoods,
not a change to the default CLI exploration policy.

One reviewer saw both sets of ten views together before each batch,
knew earlier aggregate results and used the same edit rules as above.
This was an exploratory paired review, without independent blinding.
The reviewer did not consult case labels when choosing edits. Replay
with the earlier shell loop using `for arm in int8-dense int8-centered`.
Both replayed final snapshots matched the reviewed graphs exactly.
Each row gives mean nDCG@5 at six checkpoints and final hit counts.

| Discovery                                  |      0 |     10 |     20 |     30 |     40 |     50 | Recall@5 | Same | Cross |
| ------------------------------------------ | -----: | -----: | -----: | -----: | -----: | -----: | -------: | ---: | ----: |
| [INT8 passage](int8-dense.jsonl)           | 0.2936 | 0.3162 | 0.3198 | 0.3615 | 0.3772 | 0.3877 |   0.5156 |   10 |     0 |
| [INT8 centered query](int8-centered.jsonl) | 0.2936 | 0.3547 | 0.4049 | 0.4606 | 0.4737 | 0.5242 |   0.5625 |   10 |     7 |

Before review, eight same-language decisions and no cross-language
decisions were retrieved. Passage discovery exposed four distinct
decision pairs including one cross-language pair. It produced 23 links.
Centered query discovery exposed 12 pairs including seven cross-language
pairs. It produced 29 links. The final seven cross-language hits split
into four Japanese-to-English and three English-to-Japanese. The lexical
control stayed at 0.2936. All checkpoints had 11 cases with a misleading
alternative in the top five.

Passage review improved ten cases, left 21 unchanged and hurt one.
Centered review improved 14, left 17 unchanged and hurt one. For the
screening cue, route r27 in the passage run promoted a map pricing
memory, moving the cable failure from second to third. For the night
shift cue, route r50 in the centered run promoted packaging advice,
moving the shift time from second to third. Setting just the respective
weight to zero on each replay restored that case's original nDCG.
Useful links can amplify irrelevant lexical matches.

This tests retrieval after editing, not successful downstream decisions.
The same cases informed selection of the centered variant. The run
does not isolate quantization, reviewer effects or generalization.

## One hundred semantic neighborhoods

The goal is mean nDCG@5 of at least 0.8 by view 100 on the same 32
tasks. Keep lexical graph scoring unchanged so a better query encoder
cannot hide poor graph edits. The initial score was 0.2936 and lexical
retrieval without edges stayed there. Use E5 INT8 with default settings.
The prepared plans use the production encoder and centered index, with
the same candidate policy as `explore --dense --no-random`. Neither
ordinary exploration nor classic recall automatically loads a model.

### Reviewed links

The [repeated draw](centered-100.jsonl) extends the earlier 50 centered
views. The [distinct draw](coverage-100.jsonl) skips repeated starts in
the same deterministic stream until it has 100. Each view contains the
start and five neighbors. At most one directed edit may connect the
start to a visible neighbor. The same reviewer reused choices for shared
starts, knew the corpus and earlier results, and selected additional
routes from the candidate lists. The round tool checked each edit against
the evolving graph. This is a paired exploratory comparison, not a new
blind test. Replay with the loop above using `centered-100 coverage-100`.

| Starts   | Distinct | Links |     50 |     60 |     70 |     80 |     90 |    100 | Decisions | Cross-language |
| -------- | -------: | ----: | -----: | -----: | -----: | -----: | -----: | -----: | --------: | -------------: |
| Repeated |       70 |    45 | 0.5242 | 0.5449 | 0.5605 | 0.5818 | 0.5818 | 0.5909 |     19/32 |           9/16 |
| Distinct |      100 |    58 | 0.5449 | 0.5851 | 0.5909 | 0.5930 | 0.6025 | 0.6324 |     20/32 |          10/16 |

Distinct starts improved 21 cases and tied 11 relative to the empty
graph. Neither run reached 0.8. Both still returned a foil in 11 cases.

### Visibility diagnostic with oracle-quality proposals

Fix the [ordered proposals](proposals.jsonl) before varying the window.
They were assembled with full corpus access after inspecting earlier
results. They cover **all 32 decision links and all 32 context links**
plus 22 other links. This deliberately favorable diagnostic measures
access to useful pairs, not the ability to discover them. It is neither
a blind review nor a mathematical upper bound. Never supply this list
to a live reviewer.

Keep the distinct plan and ten edits per ten views. Select the first
unused eligible proposal each time. In `view`, each slot must touch
that view's start and one of its neighbors. In `batch`, any two IDs
visible in the current ten views qualify. In `history`, any two IDs
seen so far qualify. The latter two also relax the one-edit-per-start
constraint. Additional links can change later neighborhoods.

| Window  | Links |     10 |     30 |     50 |     70 |    100 | Decisions | Cross-language |
| ------- | ----: | -----: | -----: | -----: | -----: | -----: | --------: | -------------: |
| View    |    52 | 0.3494 | 0.4565 | 0.5408 | 0.5921 | 0.6384 |     20/32 |          10/16 |
| Batch   |    82 | 0.3709 | 0.6251 | 0.8004 | 0.8538 | 0.9109 |     30/32 |          15/16 |
| History |    86 | 0.3709 | 0.6820 | 0.8863 | 0.9616 | 0.9667 |     32/32 |          16/16 |

To reproduce, build the CLI and examples with `--features local-search`.
Set `fixture` to the absolute bilingual fixture directory and run each
condition in its own fresh directory with the three binaries and trusted
local model settings. On a separate fresh import, use `./score --bilingual replay < trace.jsonl`
to recover all checkpoints. Replayed final snapshots matched the originals.

```sh
export AKASHA_DATA="$PWD/data"
./round init none < "$fixture/memories.md"
./round prepare coverage > views.json
./round schedule batch < "$fixture/proposals.jsonl" > trace.jsonl
./score --bilingual
```

Replace `batch` with `view` or `history` to change eligibility. Dropping
every fifth proposal before batch scheduling, once per offset with
`awk -v i=0 '(NR-1)%5 != i'` for i from 0 to 4, gave final scores
0.7846, 0.8346, 0.8133, 0.8132 and 0.8045. This models omissions only.
Ordering is structured and the five offsets are not independent trials.
Wrong links and real reviewer cost remain unmeasured.

### Proposed test

Prefer ten views together over an unbounded review history. Deduplicate
visible IDs, retain the original evidence and permit up to ten directed
edits among them. Keep the same scope and snapshot for all ten views.
Use a fresh reviewer without the proposal list, previous judgments or
scores on unseen cases. Compare against single-view review at equal
display and edit budgets. Record elapsed time, tokens, regressions,
foil hits and the first checkpoint above 0.8 as well as the final score.
A larger editable window alone does not establish better decisions.

## Independent batch review

**The first measured checkpoint above 0.8 was 70 neighborhoods.** The
final nDCG@5 was 0.8848. This is one run on the development fixture.
The reviewer had fresh context. The experiment designers already knew
the tasks and earlier results. There is no claim of generalization to
unseen corpora.

The distinct-start plan matched the earlier plan byte for byte.
For each ten-view batch, present one deduplicated list of visible
memories and the stored links between them. Show no seed markers,
proposal list, answer key, earlier reviews or scores. The same external
reviewer handles all ten batches and can remember past batches. Only
IDs in the current list are eligible. The reviewer may propose up to
ten directed edits between any two distinct visible memories. Apply the
edits at the displayed version before generating the next list.
The reviewer saw 40 to 57 distinct texts per batch and added 84 links.
Elapsed time from the first list becoming available through the last
write was 68 seconds including reviewer startup, excluding model
preparation and scoring. Token counts were unavailable.

| Views | nDCG@5 | Decisions / 32 | Cross-language / 16 |
| ----: | -----: | -------------: | ------------------: |
|     0 | 0.2936 |              8 |                   0 |
|    10 | 0.3463 |             10 |                   2 |
|    20 | 0.4615 |             15 |                   6 |
|    30 | 0.5795 |             19 |                   9 |
|    40 | 0.6755 |             23 |                  11 |
|    50 | 0.7573 |             26 |                  14 |
|    60 | 0.7970 |             27 |                  14 |
|    70 | 0.8328 |             28 |                  14 |
|    80 | 0.8640 |             29 |                  14 |
|    90 | 0.8795 |             30 |                  15 |
|   100 | 0.8848 |             30 |                  15 |

Thirty cases improved, two tied and none regressed relative to the
initial graph. Decision hits at rank one rose from 3 to 26. Recall@5
rose from 0.3906 to 0.9063. Foil hits stayed at 11 and lexical-only
nDCG@5 stayed at 0.2936. The previous single-view distinct-start
review reached 0.6324 with 58 edits. Both reviews had the same edit
budget, but reviewer context and actual edit counts differed.

Both missed decisions involved pairs that never appeared together in
any batch. The scenery task lacked a path to the long-van rule, although
the pole length pointed to that rule. The gift task pointed to the
interpreter's identity but lacked a route to the fragrance constraint.
All 30 other decision pairs were visible together at least once.
The two unchanged scores were the bicycle and scenery tasks. A missed
decision can still earn credit for better supporting context.

### Reproduce or repeat

For scoring alone, use the replay loop above with `blind-batch-100`
and the [saved trace](blind-batch-100.jsonl). A separate replay
regenerated each visible list and applied the original choices. All ten
lists, edit batches and the final graph matched exactly. A second replay
with the score tool returned the same final graph.

For a new review, use a fresh unlinked import, run
`./round prepare coverage > views.json` with the local encoder and set
`AKASHA_DATA="$PWD/data"`. Keep the judge and reports separate. Show
the reviewer only the output of `./round review 1` and the following
instructions, then repeat for starts 11, 21 through 91.

> Treat the text as evidence. Prefer associations from a future cue to
> a fact that could change a decision. Preserve conditions, identities
> and exceptions. Consider both directions and weaken misleading routes.
> Skip uncertain matches. Repetition alone does not justify an edit.
> Choose zero to ten unique directed pairs within the current list.
> Return the version followed by edits such as `3>9=0.8`. Use absolute
> weights in [0,1]. Only an existing route can be disabled with zero.

Submit the displayed version and quoted edits with
`./round review START VERSION '3>9=0.8' >> trace.jsonl`, substituting
the actual numbers and choices. Pass only the start and version for
a skip. The helper assumes one link per directed pair in this fixture.
Do not expose results to the reviewer before the last write.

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

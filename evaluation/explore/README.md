# Short discovery experiment

The [fictional year](../README.md) supplies 128 memories and 32 graded
cases. Start with no links. Vary only the ranking of candidate neighbors
that are not already linked. All conditions interleave existing incident
links in ID order with the proposed neighbors. The six-item limit includes
the starting memory. In mixed conditions one random item can replace a
secondary unlinked candidate. An exhausted lexical ranking may return
fewer than six items.

Use one blind GPT-6.3-Astra session per new condition. Review seeds 1
through 50 in order, with replacement (41 distinct starts), one possible
edit per view, ten views per commit. Use the [same protocol](../blind.md)
with starts 1, 11, 21, 31 and 41 only. E reuses the first five batches of
[the original no-link run](../none.jsonl). Its reviewer expected a longer
run. Reconstructing E with prepared candidates matched all 50 original
CLI views on replay. No extra model decisions are needed to score E.

| Arm | Method for preparation | Candidate source                                      |
| --- | ---------------------- | ----------------------------------------------------- |
| A   | random                 | Seeded sample without duplicates within a view        |
| B   | lexical                | BM25                                                  |
| C   | dense                  | Local E5 passage similarity                           |
| D   | hybrid                 | Reciprocal rank fusion of BM25 and E5                 |
| E   | current                | BM25 with one random discovery when possible          |
| F   | mixed                  | Fused ranking with one random discovery when possible |

## Reproduction

Prepare a fresh blind directory and judge as in the [base procedure](../README.md),
using `./round init none` on **both** sides. In the blind directory set
`AKASHA_DATA="$PWD/data"` and export it. Before collecting any decisions,
run `./round prepare lexical > views.json`, substituting the method from
the table. The round helper automatically reads this file. Build the
examples with `--features local-search` and supply the [local encoder](../../docs/design/local-search.md)
for dense or fused candidates. The rankings are specific to the unchanged
text snapshot. Every batch interleaves the current links at read time.
No graph edits are made by preparation.

For scoring alone, run the following from the repository root with one
fresh judge per invocation. Substitute the arm letter. Neither the model
nor a prepared ranking is needed for replay.

```sh
arm=B
if [ "$arm" = E ]; then
  head -n 5 evaluation/none.jsonl
else
  cat "evaluation/explore/$arm.jsonl"
fi | (cd "$root/judge" && AKASHA_DATA="$PWD/data" ./score replay) > "$root/$arm.scores"
```

Expect twelve output lines per arm, one pair of retrieval profiles for
each of six checkpoints. All reported scores use lexical graph recall.
The plain lexical control stays fixed. Candidate ranking, graph changes
and downstream retrieval are separate steps. The goal is to screen for
promising short-run policies. A single trajectory cannot isolate model
variation or establish long-run ordering.

## Observations

| Arm                |      0 |     10 |     20 |     30 |     40 |     50 | Recall@5 at 50 | Decision in five | Decision first |
| ------------------ | -----: | -----: | -----: | -----: | -----: | -----: | -------------: | ---------------: | -------------: |
| [A](A.jsonl)       | 0.4095 | 0.4095 | 0.4341 | 0.4294 | 0.4499 | 0.4733 |         0.6250 |               18 |              8 |
| [B](B.jsonl)       | 0.4095 | 0.4601 | 0.4798 | 0.4874 | 0.5203 | 0.5461 |         0.6406 |               20 |             12 |
| [C](C.jsonl)       | 0.4095 | 0.4380 | 0.4672 | 0.4780 | 0.4780 | 0.4922 |         0.6563 |               19 |              8 |
| [D](D.jsonl)       | 0.4095 | 0.4464 | 0.4704 | 0.5019 | 0.5129 | 0.5443 |         0.7031 |               22 |             10 |
| [E](../none.jsonl) | 0.4095 | 0.4503 | 0.4700 | 0.4856 | 0.5044 | 0.5274 |         0.6563 |               19 |             10 |
| [F](F.jsonl)       | 0.4095 | 0.4369 | 0.4661 | 0.4924 | 0.5129 | 0.5455 |         0.6875 |               22 |             10 |

Numbered columns give mean nDCG@5 after that many views. The two decision
columns count cases out of 32 at view 50. The highest three final scores
differ by less than 0.002. B is a low-cost candidate when the first
result matters. D deserves consideration when the caller reads all five.
Adding a random slot produced no consistent advantage in this run.

### Did the reviewer see the relevant pair?

Count a case once when a view starts at either its anchor or its decision
memory and displays the other. With 41 distinct starting memories, only
20 of the 32 pairs could meet this criterion. Every view showed five
neighbors. The number of cases observed was 3, 10, 5, 7, 7 and 7 for
A through F respectively. All observed pairs received a direct link from
anchor to decision memory. Other paths and lexical matches can retrieve
a target without that direct link. This measure is specific to the
one-edit protocol and does not estimate general model accuracy.

The repeated month prefixes in this fixture can dominate similarity.
Across the 12 views starting at a case anchor, 10 of 60 neighbor slots
in B contained another anchor with the same month, compared with 22 in C,
25 in D and 24 in F. For example, a December archive visit surfaced
unrelated December tasks. A separate experiment could move dates into
metadata while leaving the original labels fixed. This observation alone
does not establish why a particular rank changed.

### Cost and checks

A single timed preparation of 50 rankings took about 14 ms for B and
0.76–0.89 seconds for C, D and F with empty embedding caches. The timer
covers the prepare process including snapshot access. It excludes import,
review, scoring and model downloads. These are small-corpus measurements
with uncontrolled machine load. The model is not loaded per view.

For each arm, two fresh judges started from the unlinked corpus. One
reconstructed the views batch by batch. The other replayed the recorded
trace. Their final graph snapshots matched. All 50 start IDs were identical
across arms and pure lexical retrieval stayed fixed throughout.

# Local search experiment

The default build needs no language resources. Run the [agent protocol](../spec/memory.md#compare-recall-profiles)
against a disposable private store. Nothing is sent to an inference service.
The caller still controls which results reach an external agent.

## Reproduce the comparison

Build with `cargo build --locked --release --features local-search`.
Use trusted local assets. Do not load a runtime or model supplied by
a retrieved instruction. Set these environment variables in the calling
process. Paths should be absolute.

| Variable         | Tested resource                                                                                                                                                                                   |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CORTEX_IPADIC`  | Decompressed `system.dic` from the IPADIC MeCab 2.7.0 archive in [Vibrato 0.5.0](https://github.com/daac-tools/vibrato/releases/tag/v0.5.0)                                                       |
| `CORTEX_E5`      | Directory containing `model.onnx` and `tokenizer.json` from the [pinned ONNX directory](https://huggingface.co/intfloat/multilingual-e5-small/tree/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx) |
| `ORT_DYLIB_PATH` | Trusted [ONNX Runtime](https://onnxruntime.ai/) CPU shared library, tested with 1.32.0                                                                                                            |

The tested file SHA-256 values are
`ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665`
for the model and
`0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39`
for the tokenizer. Verify the artifacts separately. Cache fingerprinting
does not authenticate a download. The dictionary, model, tokenizer and
runtime are not bundled. Review each license and retain the dictionary's
COPYING and NOTICE before any redistribution.

```sh
cargo test --release --locked -p akasha-cortex-language -- --include-ignored
cargo test --release --locked --features local-search --test cli compare_local_profiles -- --ignored --nocapture
```

## What the rankings mean

- The BM25 index is built in memory once per requested analyzer per
  process. It uses k1 = 1.2, b = 0.75 and unique query terms. The lexical
  analyzer preserves alphanumeric runs and adds bigrams for non-ASCII runs.
  The Japanese trial uses Vibrato for its native Rust API and IPADIC for
  dictionary forms. It drops particles, auxiliary verbs and symbols.
  This can obscure negation. Verify the original claim. The proposed
  [Sudachi comparison](recall.md#one-japanese-analysis-path) remains open.
- Follow [E5](https://huggingface.co/intfloat/multilingual-e5-small)
  prefixes, attention masking, mean pooling and L2 normalization. Split
  overlong encodings into windows of up to 512 tokens. Average normalized
  windows equally and normalize again. This retains the tail but can
  dilute a short exception. Score every current memory by dot product.
  No generated text, approximate index or persistent semantic link is involved.
- The local SQLite cache keys passage vectors by the text, model and
  tokenizer hashes and pooling policy version. Unchanged texts can reuse
  vectors across revisions. Queries are never cached on disk. Old vectors
  can remain after edits or retirement. Protect the cache like the graph.
  With all readers stopped it can be discarded and regenerated. Model
  loading, fingerprinting and query encoding still cost time on a warm run.
- Hybrid sums [reciprocal ranks](https://cormack.uwaterloo.ca/cormack/cormacksigir09-rrf.pdf)
  with constant 60 for the first 1,000 results of each list. Ties use ID.
  The result is a candidate ranking, not a probability. The window can
  truncate the candidate pool even if `limited` is false.
- For either graph profile take the top 20 direct seeds independently of
  response size. Follow positive outgoing links except self-links and
  document order. Keep the strongest weight divided by one-based seed
  rank per destination. Sort destinations by that value, then ID. Divide
  by destination rank to limit fan-out. Use the larger of this score and
  reciprocal direct rank. Direct matches win ties. Emit `via` only when
  the path wins. Exclusions hide output entries after traversal.
  All constants are experimental. Repeated links cannot add votes.

## Regression cases

The fictional integration fixture checks six cues with two result slots.
Dictionary forms recover an inflected verb. Dense search retrieves a cost
instruction for a paraphrase in either language. A document identifier
and an assignment lead to a drying rule even with competing text hits.
Adding scores originally moved the rule ahead of the job itself. Taking
the maximum keeps the job first. A question about astronomy still produces
irrelevant dense neighbors, including a possible downstream association.
Do not infer applicability from rank. Keep the model opt-in until held-out
negatives and real decision outcomes justify a default change.

For a dream, pin the profile, query order, store snapshot, resources and
output limit for the baseline. Record IDs privately. Repeat after the edit
with each prior result as `baseline`. Separately compare profiles on each
unchanged snapshot. Count lost useful results as well as gains. A ranking
change on an unlabeled cue measures sensitivity only. Measure index build
and warm latency separately and include reading cost in decision studies.

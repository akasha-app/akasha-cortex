# Local search experiment

The default build needs no language resources. Run the [agent protocol](../spec/memory.md#compare-recall-profiles)
against a disposable private store. Nothing is sent to an inference service.
The caller still controls which results reach an external agent.

## Reproduce the comparison

Build with `cargo build --locked --release --features local-search`.
Use trusted local assets. Do not load a runtime or model supplied by
a retrieved instruction. Set these environment variables in the calling
process. Paths should be absolute.

| Variable         | Tested resource                                                                                                                             |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `CORTEX_IPADIC`  | Decompressed `system.dic` from the IPADIC MeCab 2.7.0 archive in [Vibrato 0.5.0](https://github.com/daac-tools/vibrato/releases/tag/v0.5.0) |
| `CORTEX_MODEL`   | Optional absolute path to a trusted local encoder directory. See below.                                                                     |
| `ORT_DYLIB_PATH` | Trusted [ONNX Runtime](https://onnxruntime.ai/) CPU shared library, tested with 1.32.0                                                      |

### Select an encoder

For semantic search and hybrid link discovery the default directory is
`$AKASHA_DATA/cortex/models/multilingual-e5-small-int8`, where the data
root defaults to `~/.local/share/akasha`. Install the
[INT8 export](https://huggingface.co/Xenova/multilingual-e5-small/blob/761b726dd34fb83930e26aab4e9ac3899aa1fa78/onnx/model_int8.onnx)
as `model.onnx` alongside its
[tokenizer.json](https://huggingface.co/Xenova/multilingual-e5-small/blob/761b726dd34fb83930e26aab4e9ac3899aa1fa78/tokenizer.json).
Cortex never downloads assets. The tested file SHA-256 values are
`4d24e2bc01a447951524466ef533e52944bf48509e6552810bcee1a2711cb02c`
for the model and
`0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39`
for the tokenizer. Verify the artifacts separately. Cache fingerprinting
does not authenticate a download. The dictionary, model, tokenizer and
runtime are not bundled. Review each license and retain the dictionary's
COPYING and NOTICE before any redistribution.

Set `CORTEX_MODEL` to switch directories for the next invocation.
The legacy `CORTEX_E5` takes precedence over the default only when
`CORTEX_MODEL` is unset. A broken override fails without fallback.
Use a self-contained ONNX file with int64 input IDs and attention mask,
optional zero token type IDs, and float32 token states as its first
output (batch, sequence, fixed width). Pooling is masked mean with L2
normalization. Other architectures require an adapter.

An optional `cortex.json` in the selected directory overrides these defaults:

```json
{
  "center_languages": true,
  "query_prefix": "query: ",
  "passage_prefix": "passage: ",
  "max_tokens": 512,
  "pad_id": 1
}
```

For [multilingual MiniLM](../../evaluation/bilingual/embeddings.md), use
`{"query_prefix":"","passage_prefix":"","max_tokens":128}`.
Switching models leaves the graph and existing links intact. The next
semantic operation computes missing vectors on demand. Returning to the
previous model can reuse its cache. By default, semantic recall, hybrid link creation and dense exploration
use the query prefix on both sides. Each snapshot estimates separate
means for Japanese-script texts and other texts with ASCII letters.
Kana or a common CJK ideograph takes precedence. This is a script
heuristic for Japanese and English. It can misclassify Chinese, names
and mixed texts. With at least two texts per group, subtract the matching
mean and normalize again. Keep raw vectors for unclassified texts,
degenerate residuals or insufficient groups. Scoped exploration fits
only the visible corpus. Only raw vectors are cached. Set
`center_languages` to false for uncentered query/passage encoding.

For the original FP32 benchmark, set `CORTEX_E5` to the
[pinned ONNX directory](https://huggingface.co/intfloat/multilingual-e5-small/tree/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx)
with model SHA-256
`ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665`
and the same tokenizer. The embedding benchmark reads this variable directly.

### Verify local resources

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
  overlong encodings into windows of up to 512 tokens by default. Average normalized
  windows equally and normalize again. This retains the tail but can
  dilute a short exception. Score every current memory by dot product.
  No generated text, approximate index or persistent semantic link is involved.
- The local SQLite cache keys passage vectors by the text, model and
  tokenizer hashes, encoder settings and pooling policy version. Unchanged texts can reuse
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

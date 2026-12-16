# Local search

The default build needs no language resources. Run the [agent protocol](../spec/memory.md#compare-recall-results)
against a disposable private store. Nothing is sent to an inference service.
The caller still controls which results reach an external agent.

## Configure local resources

Release archives and Nix packages include local search. For a source build use `cargo install --locked --path . --features local-search`.
Use trusted local assets. Do not load a runtime or model supplied by
a retrieved instruction. Set these environment variables in the calling
process. Use absolute paths. Set `CORTEX_IPADIC` for dictionary analysis of cues and indexed text. Set `ORT_DYLIB_PATH` to enable semantic recall and exploration. A configured resource that fails to load causes an error.

| Variable         | Tested resource                                                                                                                             |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `CORTEX_IPADIC`  | Decompressed `system.dic` from the IPADIC MeCab 2.7.0 archive in [Vibrato 0.5.0](https://github.com/daac-tools/vibrato/releases/tag/v0.5.0) |
| `CORTEX_MODEL`   | Optional absolute path to a trusted local encoder directory. See below.                                                                     |
| `ORT_DYLIB_PATH` | Trusted [ONNX Runtime](https://onnxruntime.ai/) CPU shared library, tested with 1.32.0                                                      |

### Install the default model

Run `bash scripts/install-model.sh` from a checkout or extracted archive
on Linux or macOS with curl and shasum. It downloads only the pinned model
and tokenizer over HTTPS, checks both hashes, and leaves an existing
directory untouched. Rerun to verify an existing installation offline.
Unset `CORTEX_MODEL` to use this default.

Install the CPU [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases)
for your OS and architecture separately. Set `ORT_DYLIB_PATH` to the
absolute path of its shared library (`libonnxruntime.so`,
`libonnxruntime.dylib` or `onnxruntime.dll`). Leave it unset to skip
semantic search. Dictionary analysis is independent.

To test the encoder in a fresh store, set `CORTEX_MODEL` to the installed
directory before switching data roots.

```sh
(
  set -eu
  : "${ORT_DYLIB_PATH:?Set the runtime library path first}"
  export CORTEX_MODEL="${CORTEX_MODEL:-${AKASHA_DATA:-$HOME/.local/share/akasha}/cortex/models/multilingual-e5-small-int8}"
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  export AKASHA_DATA="$scratch"
  echo '{"changes":[{"op":"add","id":"a","text":"Reduce parcel delivery costs."}]}' | akasha-cortex mutate
  echo '{"cue":"送料を抑えたい"}' | akasha-cortex recall
)
```

The result should include `a`. This checks wiring only.

### Select an encoder

For semantic search the default directory is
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
A broken override fails without fallback.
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

For [multilingual MiniLM](https://github.com/akasha-app/akasha-cortex/blob/main/evaluation/bilingual/embeddings.md), use
`{"query_prefix":"","passage_prefix":"","max_tokens":128}`.
Switching models leaves the graph and existing links intact. The next
semantic operation computes missing vectors on demand. Returning to the
previous model can reuse its cache. By default, semantic recall and exploration
use the query prefix on both sides. Each snapshot estimates separate
means for Japanese-script texts and other texts with ASCII letters.
Kana or a common CJK ideograph takes precedence. This is a script
heuristic for Japanese and English. It can misclassify Chinese, names
and mixed texts. With at least two texts per group, subtract the matching
mean and normalize again. Keep raw vectors for unclassified texts,
degenerate residuals or insufficient groups. Scoped exploration fits
only the visible corpus. Only raw vectors are cached. Set
`center_languages` to false for uncentered query/passage encoding.

For the original FP32 benchmark, set `CORTEX_MODEL` to the
[pinned ONNX directory](https://huggingface.co/intfloat/multilingual-e5-small/tree/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx)
with model SHA-256
`ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665`
and the same tokenizer. The embedding benchmark reads this variable directly.

### Verify local resources

```sh
cargo test --release --locked -p akasha-cortex-language -- --include-ignored
cargo test --release --locked --features local-search --test cli recall_with_local_resources -- --ignored --nocapture
```

## What the rankings mean

- The BM25 index is built in memory once per requested analyzer per
  process. It uses k1 = 1.2, b = 0.75 and unique query terms. The lexical
  analyzer preserves alphanumeric runs and adds bigrams for non-ASCII runs.
  The Japanese trial uses Vibrato for its native Rust API and IPADIC for
  dictionary forms. It drops particles, auxiliary verbs and symbols.
  This can obscure negation. Verify the original claim.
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
- Semantic recall combines text and vector lists by summing [reciprocal ranks](https://cormack.uwaterloo.ca/cormack/cormacksigir09-rrf.pdf)
  with constant 60 for the first 1,000 results of each list. Ties use ID.
  The result is a candidate ranking, not a probability. The window can
  truncate the candidate pool even if `limited` is false.
- For cue recall take the top 20 direct seeds independently of
  response size. Follow positive outgoing links except self-links and
  document order. Keep the strongest weight divided by one-based seed
  rank per destination. Sort destinations by that value, then ID. Divide
  by destination rank to limit fan-out. Use the larger of this score and
  reciprocal direct rank. Direct matches win ties. Emit `via` only when
  the path wins. Exclusions hide output entries after traversal.
  All constants are experimental. Repeated links cannot add votes.

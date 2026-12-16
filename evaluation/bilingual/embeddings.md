# Bilingual embedding retrieval without graph edits

This experiment asks whether a frozen encoder can surface an associated
fact expressed in another language. It uses no graph traversal, reviewer,
lexical fallback, language quota or training. The production CLI's search
defaults remain unchanged.

## Matched queries

The [probes](probes.json) reuse all 16 cross-language decision IDs in the
[bilingual set](cases.json), eight per direction. A translation expresses
the target fact directly. A paraphrase restates the fact more loosely.
The indirect cue is the original task, which may need an intermediate
fact to connect it to the target. The other 16 tasks provide a same-language
control with different content.

Search all 128 original memories minus the case's own anchor, including
for translations and paraphrases. The 32 new strings are never candidates
or calibration inputs. Rank by descending cosine, breaking exact ties by
ascending paragraph number. Only the decision ID earns credit. This differs
from the two graded targets in the [dream benchmark](README.md). A high
translation score alone cannot establish good association retrieval.

## Models and transformations

- [Multilingual E5 small](https://huggingface.co/intfloat/multilingual-e5-small)
  (MIT) recommends query and passage prefixes for asymmetric retrieval
  and query on both sides for symmetric similarity. Pairs below name the
  cue side first. `pp` reproduces the passage comparison used by the original
  dense discovery trial. `qp` is the ordinary retrieval convention. `qq`
  uses query on both sides. `bare` omits both prefixes as a control.
- [Paraphrase multilingual MiniLM L12 v2](https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2)
  (Apache-2.0) uses plain text in `mini`. Both models use CPU ONNX inference
  with masked mean pooling and L2 normalization into 384 dimensions.
- `cosine` uses those vectors directly. `global` subtracts a common mean.
  `language` subtracts the mean for each text's own language. Normalize
  again after subtraction. This is an application of language centering
  described by [Libovicky, Rosa and Fraser](https://aclanthology.org/2020.findings-emnlp.150/).
  No candidate is filtered by language. Estimate cue and candidate means
  independently when prefixes differ. The query-side calibration set uses
  the 128 original texts encoded as queries.
- `holdout` estimates language means from the other seven case groups
  (112 texts, 56 per language). The entire current task family is omitted
  from calibration but remains searchable. This sensitivity check was added
  after inspecting the first results. It is not an independent test corpus.

## Results

The four central columns count top-five hits out of 16 each. The last
two columns give top-one hits and full mean reciprocal rank for indirect
cross-language cues. [Raw ranks](embedding-ranks.jsonl) follow probe order,
or filtered case order for the same-language control.

| Mode | Centering | Translation | Paraphrase | Indirect | Same language | Indirect first | Indirect MRR |
| ---- | --------- | ----------: | ---------: | -------: | ------------: | -------------: | -----------: |
| pp   | cosine    |           4 |          2 |        0 |             6 |              0 |        0.030 |
| pp   | global    |           2 |          1 |        0 |             7 |              0 |        0.016 |
| pp   | language  |          16 |         15 |       10 |             6 |              5 |        0.441 |
| pp   | holdout   |          16 |         14 |        9 |             8 |              4 |        0.404 |
| qp   | cosine    |          10 |          7 |        3 |             8 |              1 |        0.124 |
| qp   | global    |          14 |         11 |        5 |            10 |              2 |        0.201 |
| qp   | language  |          16 |         15 |       12 |            10 |              4 |        0.467 |
| qp   | holdout   |          16 |         15 |       11 |            10 |              4 |        0.463 |
| qq   | cosine    |          10 |          4 |        1 |             9 |              0 |        0.059 |
| qq   | global    |          10 |          3 |        1 |             9 |              0 |        0.054 |
| qq   | language  |          16 |         15 |       13 |            10 |              5 |        0.486 |
| qq   | holdout   |          16 |         15 |       12 |            10 |              5 |        0.477 |
| bare | cosine    |          12 |          7 |        1 |             9 |              0 |        0.071 |
| bare | global    |          11 |          6 |        1 |            10 |              0 |        0.049 |
| bare | language  |          16 |         15 |       12 |             9 |              4 |        0.466 |
| bare | holdout   |          16 |         14 |       11 |            10 |              4 |        0.440 |
| mini | cosine    |          16 |         15 |        9 |             7 |              2 |        0.306 |
| mini | global    |          16 |         15 |        9 |             7 |              2 |        0.364 |
| mini | language  |          16 |         15 |        9 |             6 |              3 |        0.379 |
| mini | holdout   |          16 |         15 |        9 |             7 |              3 |        0.379 |

With language centering, qq retrieved 13 indirect targets in five,
including five in first place. In the held-out calibration check it
retrieved 12. Without centering, MiniLM retrieved nine and put 15 of 16
translations first. The uncorrected E5 passage comparison missed all
16 indirect targets in five. Neither changing prefixes alone nor using
a single global mean reproduced the language-specific gain.

For example, the Japanese drawing-class cue points to an English schedule
change. Its qq rank moved from 62 to 1 after language centering and
remained first under held-out calibration. The Gull Bay stopover cue
still ranked the library ticket rule 106th after centering. Identifying
the nearby library requires another fact. A graph may help with such
bridges even when translation retrieval is strong.

This corpus uses an artificial balance and one language per paragraph.
ASCII is a fixture label convention, not a production language detector.
A mixed-language sentence or a corpus where language predicts topic may
behave differently. A changing mean can move unrelated rankings. Before
adoption, test those cases and compare against uncentered MiniLM. Keep
the raw normalized embeddings so changing a mean does not require fresh
neural inference. The smallest change to test for symmetric discovery is
qq with language centering. Existing passage embeddings cannot substitute
for query-prefixed embeddings.

## Cost and reproduction

The following medians are from three fresh processes per mode. Load
includes file hashing, tokenizer and session setup and the temporary
database. Index time covers uncached encoding of the 128 memories, with
batches of up to 12. Single is the median over 32 warm single anchor
encodes, then over processes. Peak RSS is the whole process maximum
reported by macOS `/usr/bin/time -l`, converted from bytes to MiB and
summarized by the median. It includes evaluation work and model loading.
OS file caches and machine load were uncontrolled. The index and single
times exclude calibration, scoring and graph work. QP requires an extra
query-side calibration pass for centered retrieval.

| Mode | Model and tokenizer (MiB) | Load (ms) | Encode 128 (ms) | Single (ms) | Peak RSS (MiB) |
| ---- | ------------------------: | --------: | --------------: | ----------: | -------------: |
| pp   |                     464.8 |     565.7 |           159.3 |        2.23 |           1307 |
| qp   |                     464.8 |     585.4 |           161.9 |        2.27 |           1307 |
| qq   |                     464.8 |     636.7 |           174.7 |        2.34 |           1307 |
| bare |                     464.8 |     604.8 |           159.3 |        2.22 |           1307 |
| mini |                     457.2 |     565.5 |           147.7 |        2.18 |           1299 |

Enter `nix develop` in the source checkout. Set `CORTEX_MODEL` explicitly
to the [original FP32 E5 directory](../../docs/design/local-search.md#select-an-encoder)
for the FP32 runs. The CLI installer fetches the INT8 variant.
Set `CORTEX_MINILM` to a trusted directory containing the files from
[this pinned revision](https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2/tree/e8f8c211226b894fcb81acc59f3b34ba3efd5f42).
Place `onnx/model.onnx` and the root `tokenizer.json` side by side.
Their SHA-256 digests in that order are
`10f7a088420252b26caf819236ca2c9d2987afd0fc06fec7553b542a5655a05a`
and `2c3387be76557bd40970cec13153b3bbf80407865484b209e655e5e4729076b8`.
No weights or tokenizer files are distributed here.

```sh
cargo build --release --locked --features local-search --example embedding
for mode in mini pp qp qq bare; do
  /usr/bin/time -l target/release/examples/embedding "$mode"
done
```

The example uses a temporary directory and bypasses embedding cache reads
and writes. Each invocation emits one JSON line per transformation.
All ranks matched across three runs on the same machine. Repeated numerical
agreement says nothing about sampling uncertainty across datasets.

## Eight-bit model comparison

Repeat the timing protocol above with fresh FP32 controls. Run mini INT8,
mini FP32, qq INT8, qq FP32 and qp INT8 in that order three times. Keep
each tokenizer unchanged. In separate model directories, use the following
files as `model.onnx` and point the corresponding environment variable at
each directory. These are comparisons of distributed exports. Conversion
and graph optimizations may also affect the results.

- `CORTEX_MODEL` uses [Xenova's INT8 export](https://huggingface.co/Xenova/multilingual-e5-small/blob/761b726dd34fb83930e26aab4e9ac3899aa1fa78/onnx/model_int8.onnx)
  with SHA-256 `4d24e2bc01a447951524466ef533e52944bf48509e6552810bcee1a2711cb02c`.
- `CORTEX_MINILM` uses [the ARM64 INT8 export](https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2/blob/e8f8c211226b894fcb81acc59f3b34ba3efd5f42/onnx/model_qint8_arm64.onnx)
  with SHA-256 `783fea82d71a58179b830a4dbd2d58447e640609e98eedf9ffa12622d375a672`.

| Mode      | Model and tokenizer (MiB) | Load (ms) | Encode 128 (ms) | Single (ms) | Peak RSS (MiB) |
| --------- | ------------------------: | --------: | --------------: | ----------: | -------------: |
| mini INT8 |                     121.6 |     358.7 |           151.6 |        1.86 |            537 |
| mini FP32 |                     457.2 |     602.2 |           152.1 |        2.16 |           1299 |
| qq INT8   |                     128.9 |     366.5 |           168.5 |        1.94 |            543 |
| qq FP32   |                     464.8 |     639.7 |           183.6 |        2.47 |           1307 |
| qp INT8   |                     128.9 |     424.8 |           169.0 |        2.05 |            543 |

[INT8 ranks](int8-ranks.jsonl) matched across the three processes for
each mode. The scoring conventions above apply.

| Mode | Centering | Translation | Paraphrase | Indirect | Same language | Indirect first | Indirect MRR |
| ---- | --------- | ----------: | ---------: | -------: | ------------: | -------------: | -----------: |
| mini | cosine    |          16 |         15 |        9 |             6 |              2 |        0.315 |
| mini | global    |          16 |         15 |        9 |             7 |              2 |        0.363 |
| mini | language  |          16 |         15 |        9 |             6 |              3 |        0.378 |
| mini | holdout   |          16 |         14 |        9 |             7 |              2 |        0.346 |
| qq   | cosine    |           6 |          2 |        1 |             9 |              1 |        0.088 |
| qq   | global    |          10 |          3 |        1 |             9 |              0 |        0.052 |
| qq   | language  |          16 |         15 |       12 |             9 |              4 |        0.471 |
| qq   | holdout   |          16 |         15 |       12 |            10 |              3 |        0.434 |
| qp   | cosine    |          10 |          7 |        2 |             8 |              0 |        0.097 |
| qp   | global    |          14 |         10 |        5 |            10 |              1 |        0.197 |
| qp   | language  |          16 |         15 |       11 |            10 |              6 |        0.521 |
| qp   | holdout   |          16 |         15 |       11 |            10 |              4 |        0.455 |

E5 qq INT8 with language centering is a candidate for short-lived CLI
processes. It saved about 273 ms on setup, but only 15 ms on encoding
128 texts. With held-out calibration both precisions found 12 indirect
targets in five results, while first-place hits dropped from five to three.
For plain cosine, MiniLM INT8 found nine indirect targets versus one for
E5 qq INT8. No experiment here measures downstream dream edits or mixed
language detection.

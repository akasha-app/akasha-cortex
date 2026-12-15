# Finding a starting point and following an association

**Proposal.** The [agent protocol](../spec/memory.md) describes the running
CLI. The requests and ranking alternatives below are design candidates.
No new model, index or permission is assumed.

## One decision, three different failures

A fictional print studio receives “Can we hand this over tonight?” Its
notes say “Frost collection moved to this evening” and “Reed stock needs
overnight drying after coating.” A job assignment connects Frost to reed
stock. The agent needs to check coating time before making a promise.

| Failure         | Diagnostic                                                                               | Smallest repair to try                                                                                       |
| --------------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| No start        | Neither the task nor its vocabulary identifies Frost.                                    | Pass the known job ID or recent task context. If only wording differs, compare an alias and a local encoder. |
| No path         | The right job appears but nothing connects it to its material.                           | Inspect the assignment. Add a supported directed link or follow a shared identifier.                         |
| Lost in ranking | Following the job by ID finds the instruction, but the cue returns only generic matches. | Change candidate selection or presentation. A better tokenizer alone cannot remove a hard ranking barrier.   |

A semantic model can associate “hand over” with “collection.” It cannot
deduce which stock a particular job used from those words. Conversely,
a job ID and an explicit link can find a crucial instruction even when
the two texts have no words in common. With no identifying context, ask
for the job instead of guessing from the nearest vector.

## Let a dream inspect less

Extend `inspect` with a single selection used for counts, enumeration and
detail. Start with explicit source sets, type, changed-since version and
IDs. Compose selectors by intersection. Return only requested fields.
A fictional request for a bounded inventory might be:

```json
{
  "sources": ["studio-a", "studio-b"],
  "type": "memory",
  "since": 12,
  "fields": ["id", "rev", "bytes", "outgoing"],
  "limit": 20
}
```

- Use the opaque source keys returned by ingestion, including unchanged
  receipts. For ordinary writes, select by the stored source reference.
  An empty set selects nothing. Unknown selectors fail explicitly.
- Apply the selection before pagination, counting and serialization.
  Pin the upper generation on the first page. A current inventory with
  `since` returns surviving records changed after that generation. A
  change report must also include retired IDs. Do not infer removal from
  a missing page. Separate document order (`next`) from semantic links
  when counting neighbors.
- Obtain a count without text, fetch an ID page, then request only the
  necessary records. Support a bounded text excerpt only when requested.
  Show truncation. Check the full relevant conditions before editing.
  Use one snapshot and stream pages when the caller needs the whole set.
  Push selection into the store so it need not reconstruct every record
  for every page. Counts and IDs can also be sensitive.
- Projection minimizes disclosure to the caller. It cannot isolate
  processes sharing store access. Obey the caller's actual permissions.
  If the evidence cannot be reviewed, leave the edit pending.

Keep the graph read-only while investigating. A dream may use a saved
set of cues and compare returned IDs, rank changes and paths before and
after a batch. Start with JSONL requests sharing one loaded graph and
one encoder instance. Let the caller keep the baseline. A version check
today rejects stale reads. It cannot reproduce an earlier ranking.
Add historical ranking only if paired results prove inadequate. That
would also require the earlier analyzer, model and ranking policy.

## Retrieve candidates before spending the answer budget

The current [rank order](../../crates/recall/src/lib.rs) places every
direct match above every link, then every shared term. It keeps only the
strongest class per result. With five direct hits and five output slots,
a link cannot introduce a new result or promote a direct hit. Increasing
the number of lexical candidates can make that effect worse.

First compare three policies on **the same** candidate set and total
response bytes. Keep the search work limit independent of the output
count. Deduplicate by revision and retain the best reason from each
channel for diagnostics.

1. Keep the existing order as the control.
2. Let the agent explicitly follow the best seed with `from`. Charge
   both calls and all returned text. This needs no new ranking policy.
3. Compare a single response merging direct and associated rankings.
   Rank direct matches by lexical relevance. Rank linked neighbors by
   seed relevance times edge weight, keeping the best path per target.
   Use a separate shared-term control. Compare document adjacency with
   and without traversal, since consecutive paragraphs may change topic.
   Try [reciprocal rank fusion](https://cormack.uwaterloo.ca/cormack/cormacksigir09-rrf.pdf)
   across lists, summing `1 / (k + rank)` once per list containing the
   target. Break ties by direct rank then ID. A neighbor ranked first in
   its list can beat a weak direct hit. Repeated paths within one list
   earn no extra votes. Test an irrelevant first neighbor as a negative
   case. Do not reserve a mandatory number of slots for any channel.

Use direct ID lookup for a requested record. Keep ordinary explanations
compact. When diagnosing a known miss, optionally report whether a target
matched a cue, was expanded, or lost at the final cutoff. Return no
information about inaccessible targets. A lookup must not train its own
ranking.

## What a local language component buys

| Input pair                              | Candidate method                                                                                                            | Important counterexample                                                                                    |
| --------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `発送した` and `発送する`               | Compare [Sudachi](https://aclanthology.org/L18-1355.pdf) dictionary forms and compound segmentation with character bigrams. | Both already share characters. Require a gain over bigrams. Keep exact identifiers and original conditions. |
| `送料を抑えたい` and `配送コストの削減` | Compare explicit aliases and a multilingual text encoder with no shared query hints.                                        | A similar instruction to prioritize speed over cost may rank highly.                                        |
| A proof code and its assigned material  | Traverse a verified assignment.                                                                                             | A reassignment must retire the old path even if the texts remain similar.                                   |

Run the [Japanese analyzer experiment](recall.md#one-japanese-analysis-path)
and the encoder independently, then together. Avoid counting surface forms,
stems and bigrams from one span as independent votes. Compare the combined
lexical list, a dense list and one-hop expansion with the same fusion
rule. A vector match is a temporary candidate, never a durable assertion.
Do not force a nearest neighbor for an unrelated question. Evaluate
abstention on held-out negatives before enabling dense-only suggestions.

One offline candidate is [multilingual E5 small](https://huggingface.co/intfloat/multilingual-e5-small)
([technical report](https://arxiv.org/abs/2402.05672)). Use its query and
passage prefixes even for Japanese. Cache normalized passage vectors by
revision and encoder fingerprint. Split overlong text into bounded search
windows pointing back to the qualified source. Never silently lose a tail
condition. Start with exact dot products. At 10,000 fictional single-window
records, 384 float32 components cost about 14.6 MiB before metadata and model
memory. Measure cold loading and query encoding separately before adding
an approximate index. Keep lexical lookup available offline without model
files. Never fetch a model during recall. Verify redistribution terms for
each model, tokenizer, runtime and dictionary before bundling.

## Decision test

Hold the graph fixed when changing retrieval. Hold retrieval fixed when
evaluating a dream. Use unseen paraphrases, direct identifiers, misleading
negations, rare exceptions, unrelated cues and a changed assignment.
Separate document metadata from prose in a control so indexing a repeated
summary does not masquerade as a better association.

Measure seed coverage, reachable targets, final top-k and displaced useful
results separately. Score the caller's final commitment, clarification or
abstention under the [same budget](evaluation.md#matched-comparisons).
Include model startup, peak memory, index rebuild, extra agent calls and
bytes inspected by the dream. Prefer the simplest path that preserves the
decision improvement. A higher hit rate alone cannot justify a model.

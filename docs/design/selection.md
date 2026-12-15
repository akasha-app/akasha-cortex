# Choosing one reference for Cortex

**Comparison baseline.** Keep Ghost's model-free retrieval path intact
for comparison with the [Cortex implementation](../concept.md).
This document selects the closest existing control. It does not prescribe
the Cortex implementation. No upstream code, database format, prompts or
fixtures are adopted. No cross-engine comparison has run.

## How the choice was made

The unit of comparison is the path from accepting an observation to using
it in a later decision. Cognitive architectures specify parts of that path
in models of an agent. Tools ship concrete policies. This comparison charges
each for the missing work, including behavior a caller would need to supply.

First require a local path from admitted text to useful recall without a
language model, a mandatory service or an engine that takes actions. An
external dream must be able to inspect memory and submit changes. A Rust
CLI is fixed for Cortex. The language of a reference has no weight.

Among candidates that meet those constraints, prefer the one requiring
the fewest new policy decisions to handle **changed facts and discovery
from partial cues together**. An obsolete answer can cause harm even when
retrieval is fast. An exact-key store alone cannot surface a consideration
the caller did not know to ask about. Prefer autonomous link formation
when the other properties are comparable. Do not score publication counts
or combine unrelated benchmark numbers.

### Same questions for all seven

| Approach | What experience changes                                                                | How an unrequested association appears                                                                                   | What happens when a fact changes                                                                                               |
| -------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| ACT-R    | References can raise accessibility. Procedures can be compiled separately.             | Context spreads through slot values in an encoded model. A modeler must supply the representation and request.           | Matching chunks can merge. Competing values need a modeled correction rule.                                                    |
| Soar     | Episodes accumulate, semantic activation can adapt and chunking can learn productions. | Working memory can bias semantic retrieval along links. The agent supplies cues and the problem-solving trace.           | An identifier can be overwritten or a new one created. The agent must reconcile old rules and current state.                   |
| LIDA     | Selection can strengthen representations and learning can add new ones.                | Percepts cue events that processes assemble into a situation.                                                            | Reassembly accommodates new cues. The cited theory supplies no ready policy for a backdated correction.                        |
| Alaya    | Access changes strength and co-retrieval can create or reinforce links.                | Lexical episode hits or vectors seed one outgoing hop in the inspected query path.                                       | Supersession can retire a semantic node. Historical source episodes remain a separate search surface.                          |
| MemCore  | An agent edits nodes, links and weights.                                               | Vector candidates lead to graph neighbors. The external organizer can add missing connections.                           | Editing a named node can preserve links and weight. Reconstructing an earlier decision needs additional history.               |
| Ghost    | Direct hits accumulate usage signals. Returning a pair strengthens existing edges.     | Optional maintenance links entries by shared entities or topics even without vectors. Context expands from ranked seeds. | Replacing a key creates a revision and carries links forward. This is useful for stable topics and risky when meaning changes. |
| Graphiti | Ingested events change entities and temporal facts.                                    | Extracted relationships support graph search.                                                                            | Relationships distinguish effective time from when invalidation was recorded. This is the strongest temporal fit.              |

| Approach | Local operation without an LLM                                                                          | Fit for an external dream and one person's long history                                                                             | Evidence and main cost of adoption                                                                                                 |
| -------- | ------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| ACT-R    | Yes, given a cognitive model                                                                            | The caller must encode text and map task context to buffers.                                                                        | Detailed equations and human retrieval experiments. The bridge from arbitrary text to chunks is a major design of its own.         |
| Soar     | Yes, given a Soar agent                                                                                 | Native episode recording depends on a working-memory cycle and procedural rules.                                                    | Operational manual. Supplying a second problem solver or replacing it with custom plumbing changes the comparison.                 |
| LIDA     | No LLM inherent in the theory                                                                           | The agent's attention and selection cycle is integral to learning.                                                                  | The paper separates proposed and demonstrated mechanisms. Extracting a standalone engine leaves the learning trigger unspecified.  |
| Alaya    | Yes, lexical retrieval and externally supplied knowledge                                                | Supports external extraction. The link direction and separate episode store complicate recall after correction.                     | Executable design in Rust. Closest alternative for automatic association formation.                                                |
| MemCore  | No generative LLM needed. Query mode uses an encoder.                                                   | Strong external organization workflow. Its daemon, vector-first query and file layout would all change.                             | Operational CLI and agent procedure. Strongest fit if manual graph organization is the priority.                                   |
| Ghost    | Yes, both encoder and reranker can be disabled                                                          | Standalone context selection, explicit link edits, curation and invoked maintenance. Pairwise relinking is costly as history grows. | Inspectable version and retrieval paths. No evidence here that its reported benchmarks transfer to this configuration or language. |
| Graphiti | Standard episode ingestion uses model clients. A direct structured path moves extraction to the caller. | A graph backend and entity resolution add operational work. Adaptive utility from later choices would need another mechanism.       | Concrete temporal representation. Prefer it if reconstructing historical facts becomes the main objective.                         |

## One decision that distinguishes the finalists

A fictional studio puts the winter show on white stock. A separate note
requires overnight drying for that show. A caller asks for a gallery sample
to ship today without naming drying. Later a correction replaces white with
ivory. A duplicate correction arrives. Finally a different show is requested.
Give each system the same admitted text, no hand-written bridge from
“gallery” to “drying” and the same answer budget.

- **Discovery.** If the request hits the show entry, Ghost can reach the
  drying note after relinking on distinctive shared terms. Alaya can form
  a new link when both items have already been returned together. That
  mechanism alone cannot bootstrap the first joint retrieval. Neither
  guarantees discovery if the request has no usable seed. Test that case
  separately, including Japanese text without spaces.
- **Correction.** Ghost can update the stock key without replacing the
  drying note. An inherited link still needs scrutiny if the new stock
  changes drying requirements. In Alaya, a retired semantic node is filtered
  in the inspected query path, but a lexical match to the original episode
  can still surface the earlier statement. Check what the caller sees,
  including the distinction between history and current advice.
- **Learning.** Repeat the same unhelpful pair, replay a saved decision and
  forward a duplicate. Count changes in ranking, factual support and
  independently justified credit separately. Then change the show. A route
  that retrieves the old exception as current advice fails even if its
  average rank improved.

These are predictions from the mechanisms. In particular, no candidate
has demonstrated that its own retrieval changed the user's decision for
the better. A second uncontrolled lookup is not an outcome label.

## Why Ghost comes first

ACT-R has a particularly clear account of access given a representation.
The earlier preference for it underestimated the cost of inventing that
representation, its acquisition and correction. Soar and LIDA require more
of an agent than Cortex owns. MemCore naturally moves reflection outside
the tool but also moves much association building there. Graphiti solves a
harder temporal problem while leaving the feedback loop open.

The closest choice is Alaya versus Ghost. Alaya wins on forming links from
joint retrieval. Ghost wins on accepting a changed keyed entry and finding
a new neighbor before the pair has ever been shown together. Those two
cases break the tie. This assumes that callers can supply stable topic
keys and that local text overlap is informative. Test both assumptions
before committing to the approach.

## Freeze the reference before changing it

Use [Ghost revision 320518a](https://github.com/rcliao/ghost/tree/320518a174b44ad316d43c7f9411c83a9dff4f3e)
as a behavioral reference. This is a supported configuration, not the
default installation. Use a single authorized namespace,
`GHOST_EMBED_PROVIDER=none`, `GHOST_RERANKER=none`, default bounded
expansion, no experimental ranking switches and explicit relinking after
each synthetic day. No learned model is required for this profile.

1. Keep keyed entries, revisions, typed weighted links and the native
   treatment of inherited links and access history.
2. Keep pinned context, ranked text search, bounded neighbor expansion,
   the reference scoring and output budget. Preserve the distinction
   between direct matches and neighbors.
3. Preserve the reference access updates, reinforcement of existing edges
   and maintenance rules in the comparison. Record order, budget cutoffs,
   links and counters before and after each step. Use isolated state copies
   for replay so a measurement cannot train the live store.
4. Do not add a custom credit formula, personalized walk, chunk compiler,
   separate cue store or new forgetting law to the reference.

**Product boundary.** Exercise unmodified behavior only on synthetic data.
Cortex must enforce authorization, erasure, current corrections and safe
replay independently of retrieval quality. A topic version does not encode
an arbitrary effective interval. A namespace alone does not establish
authorization. Reject unsafe results and report the failure. Record any
required semantic change as a separate variant, including any departure
from inherited edge credit. Never silently count a repaired result as a
reference success.

## What would reverse the choice?

- The inspected topic tokenizer strips non-ASCII letters from token ends.
  An all-Japanese token can disappear from that channel. Full-text search
  separately [indexes CJK bigrams](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/cjk.go#L13-L99).
  Compare English, Japanese and mixed cues
  without providing translated hints. If most useful links need manual
  keys or a model, the rationale for Ghost weakens.
- The relinker compares pairs before limiting retained links. At 100,000
  live entries that is 4,999,950,000 unordered pairs per full pass. This
  is a count, not a measured latency. If it exceeds the maintenance budget,
  test a smaller candidate set as one explicit deviation.
- If new associations from experience matter more than topic overlap,
  compare Alaya as a separate intact arm. If reliable answers require
  extensive temporal reconstruction, reopen Graphiti. If neither beats
  simple versioned text retrieval on decisions, keep the simpler control.

## Primary sources and inspected paths

- [ACT-R manual](https://act-r.psy.cmu.edu/actr7.x/reference-manual.pdf),
  [Soar semantic memory](https://soar.eecs.umich.edu/soar_manual/06_SemanticMemory/),
  [procedural learning](https://soar.eecs.umich.edu/soar_manual/04_ProceduralKnowledgeLearning/)
  and [Franklin et al. on LIDA](https://ccrg.cs.memphis.edu/assets/papers/2013/franklin-ieee-tamd11.pdf).
  See the [detailed reading](../references/cognitive-architectures.md).
- Alaya's [retrieval](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/alaya/src/retrieval/pipeline.rs#L27-L189),
  [outgoing traversal](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/alaya/src/graph/activation.rs#L24-L47)
  and [creation of associations](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/alaya/src/graph/links.rs#L59-L84).
- MemCore's [query path](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/src/handler.rs#L1080-L1128)
  and [external organization](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/SLEEP.md).
- Ghost's [encoder switch](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/embedding/embedding.go#L212-L237),
  [reranker switch](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/embedding/reranker.go#L177-L195),
  [context assembly](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/context.go#L357-L995),
  [revision handling](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/sqlite_crud.go#L161-L303),
  [relinking](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/sqlite_crud.go#L618-L739),
  [topic extraction](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/entity/topic.go#L149-L162)
  and [credit updates](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/edge.go#L527-L574).
- Graphiti's [integration requirements](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/README.md#L77-L84),
  [episode processing](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/graphiti_core/graphiti.py#L733-L758)
  and [temporal representation](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/graphiti_core/edges.py#L76-L103).
- [License evidence and independent implementation policy](../references/prior-work.md#independent-implementations-reviewed).

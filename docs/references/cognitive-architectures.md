# What is one memory?

Three architectures give different answers because they learn different
things. A remembered situation, a claim about it and a shortcut learned
from solving a problem can have different lifetimes. The practical test
for Cortex is whether correcting one leaves the other two in the right state.

This is a reading of primary sources. The studio examples below are our
own interpretations. No architecture was run or benchmarked.

## ACT-R — a structured item and the conditions of its retrieval

The [ACT-R 7.30+ Reference Manual](https://act-r.psy.cmu.edu/actr7.x/reference-manual.pdf)
defines chunks with named slots. Two names can designate the same chunk.
The `equal-chunks` operation also recognizes matching slot sets with
equivalent values. The `merge-dm` operation registers another reference
when an equivalent item already exists. See the manual entries for
`chunk-slot-equal`, `equal-chunks`, `merge-chunks` and `merge-dm`.
A similar cue may help find an item without making the two items equal.

[Anderson et al., An Integrated Theory of the Mind (2004), pp. 1041–1044](https://www.cs.utexas.edu/~dana/ACT-R.pdf)
describe how past presentations and current cues affect accessibility.
A cue shared by many facts can contribute less to each. The manual's
`print-chunk-activation-trace` diagnostics distinguish base activation,
spreading, partial-match penalties and noise. These mechanisms depend on
model settings. The architecture does not choose a personal ontology for us.

A separate mechanism, production compilation, can combine successive
procedural steps under constraints. Merging two equivalent descriptions
and learning a faster procedure solve different problems.

**Transfer.** Use structured conditions for equality and eligibility.
Test a penalty for ambiguous cues. Keep identity, support and practice
separate. Two imports of the same notice might match exactly, but neither
another import nor another query supplies an independent witness. Unequal
values also need an explicit correction policy. Similarity cannot decide
which value was valid at a given time.

## Soar — an episode, a long-term identifier and a learned rule

The official manual separates three operations.

- [Episodic memory](https://soar.eecs.umich.edu/soar_manual/07_EpisodicMemory/)
  captures a top-state working-memory structure at configured boundaries,
  subject to exclusions. A partial structure can cue retrieval. Positive
  and negative cues can distinguish similar situations. By default the
  structures used by the memory interfaces themselves are excluded.
- [Semantic memory](https://soar.eecs.umich.edu/soar_manual/06_SemanticMemory/)
  stores attributes and values under long-term identifiers. An existing
  linked identifier can be overwritten by `store`, while `store-new`
  creates a separate structure. Retrieval can use recency, frequency or
  base-level activation. Optional contextual spreading adds to the latter
  and has bounds on both depth and recipients per source.
- [Procedural knowledge learning](https://soar.eecs.umich.edu/soar_manual/04_ProceduralKnowledgeLearning/)
  explains how a result produced in a substate can give rise to a rule
  that reproduces it under relevant conditions. The term _chunk_ here
  refers to a learned production. Learning can generalize even from one
  problem-solving trace. It is configurable and disabled by default in
  the cited manual.

**Transfer.** Preserve the distinction between a past decision and the
current knowledge it consulted. Keep the inputs that explain why a shortcut
worked. Limit spreading by work as well as depth. A destructive overwrite
loses the old explanation. A learned rule that returns a past value can
bypass a correction. Prefer a cue that retrieves the relevant decision key
and reevaluates its current conditions. Cortex has no authority to execute
a learned action.

## LIDA — constructing a situation and selecting what persists

[Franklin et al., LIDA: A Systems-level Architecture for Cognition, Emotion,
and Learning (2014), pp. 5, 8 and 18](https://ccrg.cs.memphis.edu/assets/papers/2013/franklin-ieee-tamd11.pdf)
describe a cycle in which a percept cues associated events. Processes in
a workspace combine them with recent context to form a current situation.
Competing coalitions select content for broadcast. Selection influences
learning across several distinct representations.

In the conceptual model, perceptual learning can add concepts and relations
to an associative network. Episodic learning retains event context.
Procedural learning concerns schemes for choosing actions. Adding a
representation differs from reinforcing an existing one. Current activation
captures momentary salience while base activation changes across cycles.
The paper explicitly reports uneven implementation and validation across
these mechanisms at publication. Its account of learning is not a benchmark
for an agent memory product.

**Transfer.** Assemble a temporary view for a task. Let an external agent
propose a durable abstraction with supporting examples and counterexamples.
Do not save every combination or give all visible items learning credit.
Visibility in an assistant's context provides no evidence that a particular
item helped. The broadcast model also supplies no policy for correcting a
time-limited preference or withdrawing private evidence.

## One change, three different things to preserve

Consider a fictional studio. Ordinary proofs use blue stock. A notice sets
white stock for exhibition copies of the winter show. On day 12 a correction
arrives stating that ivory took effect on day 10. A copy was ordered on
day 11. A second copy of the same correction arrives on day 13.

| Lens  | Useful representation                                                                                                  | Failure if copied without adaptation                                                                  |
| ----- | ---------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| ACT-R | Separate default and exception descriptions. Include the show and copy type in the exception.                          | An additional reference could raise accessibility even though the copied correction adds no support.  |
| Soar  | Preserve the day-11 situation, the current stock description and the conditions behind the lookup shortcut separately. | Overwriting the only description loses what the agent knew. A shortcut returning white becomes stale. |
| LIDA  | Bring the show, copy type and recent notice together for the current decision.                                         | Persisting the whole temporary view could turn a show-specific choice into a general preference.      |

These are modeling choices, not predictions that the architectures will
parse a notice or resolve a correction unaided.

The [existing engines](prior-work.md#independent-implementations-reviewed)
also expose different update boundaries.
[Alaya](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/alaya/src/lifecycle/consolidation.rs#L78-L103)
links semantic knowledge to episodes.
[MemCore](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/SLEEP.md#L183-L199)
leaves regrouping to an agent.
[Ghost](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/sqlite_crud.go#L161-L232)
versions a keyed entry.
[Graphiti's temporal edge](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/graphiti_core/edges.py#L76-L105)
illustrates the additional distinction between when a relationship stopped
holding and when the system recorded that change. These choices can coexist.

## Consequences for the Cortex proposal

- **Keep the event.** Retain the permitted source reference and its arrival
  time. A later correction does not rewrite what arrived on day 11.
- **Revise the claim.** Keep the blue default. Record white before day 10
  and ivory from day 10 within the exhibition scope. A query about day 11
  as known then yields white. A corrected view of day 11 yields ivory.
  The second copy changes neither answer nor independent support.
- **Retain a useful cue conditionally.** “Gallery sample” may point to
  the stock lookup. It supplies neither the type of copy nor the color.
  Invalidate a shortcut that cached white. Keep a route to the decision
  key only if the cue still applies and its own support survives.
- **Reconstruct the view.** A task can bring the exception and a related
  drying note together. That does not give them a common identity, validity
  period or permission label for future use.

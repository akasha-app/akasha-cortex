# How Cortex finds related memories

**Proposed design.** A revision is the unit of correction. A search term
is a way to find a revision. A learned association is a claim about when
a lookup helped. Each has a different reason to change. Keep the text and
its evidence durable, rebuild search features, and retain the reason for
each learned association. The [Ghost profile](selection.md) is a control.

## Which problems have existing answers?

| Problem | What prior systems offer | Cortex choice and cost |
| --- | --- | --- |
| A Japanese note is searchable but never becomes a neighbor | Ghost segments Japanese for [full text](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/cjk.go#L13-L99), while its [topic tokenizer](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/entity/topic.go#L149-L162) trims non-ASCII ends. MemCore offers multilingual embeddings. | Share one local analyzer between lookup and association discovery. Measure dictionary startup and coverage before adding an encoder. |
| A full relink compares every pair | Alaya creates links among retrieved results. MemCore [scans vectors](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/src/index.rs#L242-L249) at query time. Neither gives a bounded way to discover an unseen pair from text. | Retrieve neighbors on demand from an inverted index. This saves rebuild work but can miss a neighbor beyond the candidate budget. |
| Frequent output reinforces itself | Alaya can create links from co-retrieval. Ghost strengthens existing links. ACT-R discounts ambiguous cues, but that cannot tell whether an answer helped. | Cap broad cues during discovery. Keep exposure separate from demonstrated benefit. Sparse feedback means fewer learned shortcuts. |
| Editing a topic carries obsolete links forward | Ghost transfers links across versions. Graphiti distinguishes effective time from the time a change became known. | Resolve a topic at the requested times. Bind evidence and learned credit to the actual revisions. Revalidation costs more than copying edges. |
| Repeated work deserves a shortcut | Soar learns procedures from problem solving. LIDA assembles a situation from current and remembered information. | Learn where to look, then assemble a temporary answer. The external agent still interprets the situation and chooses an action. |

See the [source comparison](selection.md#primary-sources-and-inspected-paths)
and [cognitive architectures](../references/cognitive-architectures.md).
The choices below form one testable proposal. No benchmark is implied.

## One Japanese analysis path

Start with local Sudachi analysis and the Core dictionary as a trial
configuration. Compare Full for proper names. Keep surface text, source
offsets and exact identifiers. Generate the same kinds of terms for a
stored revision, an incoming query and a neighbor lookup.

1. Preserve identifiers such as `PX-17` intact. Match exact surface forms
   before normalized alternatives. Keep original text for explanations.
2. Take long compounds in C mode and retain their B components when
   available. Index useful content words by dictionary form for conjugation
   and normalized form for spelling variation. Keep position and span
   relationships. A whole compound and all its parts at one span can
   contribute at most one best match per query concept.
3. Keep overlapping character bigrams as a lower-priority fallback for
   unknown terms and failed segmentation. Preserve single-character exact
   terms. Compare a whole-query bigram fallback when there are too few
   lexical hits. Never treat a shared reading alone as proof of identity.
4. Keep negation, exceptions, dates and modality in the source. A term
   match cannot turn “do not ship” into permission to ship. Structured
   applicability and corrections are evaluated separately.

For example, a fictional note containing `特別展` (special exhibition)
may be relevant to a query about an exhibition. A match on a component
is weaker than a match on the entire show name. The exact segmentation
depends on the pinned dictionary. A product code shared by unrelated shows
does not make the shows identical.

[Takaoka et al.](https://aclanthology.org/L18-1355/) describe Sudachi's
segmentation levels and normalization. [NTCIR retrieval experiments](https://aclanthology.org/www.mt-archive.info/NTCIR-2002-Moulinier.pdf)
motivate comparing word and bigram indexing. Neither establishes the best
configuration for short personal memories.

Pin analyzer, dictionary digest, normalization and index schema together.
Keep an independently usable exact and bigram index. If the analyzer is
unavailable, expose degraded lexical coverage and use that index only.
On upgrades, rebuild from permitted current inputs and switch generations
atomically after replaying intervening changes and erasures. Never mix
different generations' term IDs. A dictionary change creates no new evidence.

Persist opaque route and target IDs independent of token IDs. For a lexical
trigger keep the permitted original span or a resolvable source reference,
its revision, scope, analyzer fingerprint and the cases used to check it.
Treat the span and derived forms as protected data. On upgrade reanalyze it
alongside the index. Compare the old and new matches on retained positive
and negative cases. A changed match set, missing source or insufficient
checks suspends the trigger pending validation. Switch approved bindings
with the index. While degraded, disable triggers requiring unavailable
features. Independent structured keys remain usable. Reproduce an old
ranking only with its retained inputs and matching generation. Otherwise
report limited replay fidelity. Erasure overrides reproducibility.

The inspected [Rust analyzer license](https://github.com/WorksApplications/sudachi.rs/blob/1c21940d1ca6b045eb211ecc1cdb767326f3783f/LICENSE)
and [dictionary project notice](https://github.com/WorksApplications/SudachiDict/blob/830bf9e1313f6f75235ba87ee041e144dbcad8c1/README.md#licenses)
indicate Apache 2.0. The latter identifies UniDic and NEologd material.
Check the actual release pair, binary compatibility, component terms and
notices before packaging. No dictionary, code or word list is bundled here.

## Discover neighbors without a permanent similarity graph

For each authorized search partition maintain postings from a term to
matching revisions and a reverse list for replacement and erasure. Index
a new revision once. Retire stale postings at the same visibility boundary
as the correction. Historical lookup uses its own eligible revision set.
Filter by permission before computing document frequencies or allocating
candidate slots.

For a request, use direct identifiers, lexical hits and permitted recent
context as seeds. For each of the best few seeds, take distinctive terms
from that revision, even if absent from the query. Read short posting lists
first. Skip overly common terms for expansion only. Bound seeds, terms per
seed, postings inspected, distinct candidates, outgoing explicit links
and total work across refinements. Reserve room for direct matches.
One expansion step is the initial limit. Deduplicate by revision and keep
the strongest supported path per candidate. Expose truncation.

For example, with four seeds, six terms each and at most 32 postings read
per term, expansion reads at most 768 posting entries before the global
cap. This illustrative bound excludes initial retrieval, eligibility
checks, explicit links and the cost of fetching a posting. Enforce limits
while reading, before sorting a potentially enormous list. Track skipped
candidates against exhaustive search on small histories.

This borrows the candidate-generation idea of [Bayardo, Ma and Srikant](https://www.bayardo.org/ps/www2007.pdf).
Their exact similarity join and this bounded approximation have different
guarantees. The approximation trades recall for work. It avoids a scheduled
all-pairs pass. It cannot find arbitrary synonyms with no shared evidence.

## What survives a request

A temporary neighbor is explained by matching spans and the index version.
It vanishes after the request. Store explicit relations supplied with evidence
and scoped retrieval routes justified by experience. One can be withdrawn
without changing the other. Repeated exposure alone never creates or
strengthens a durable edge.

### Weak associations from independent observations

Cortex can update discovery without a dream or caller feedback. Start with
typed events that declare a task, a subject and a related topic. Use only
pairs sharing that event's subject and task. Never pair all terms in a
session. An event linking a dispatch job to a drying check can contribute
one directed association from that job class to the drying topic. Plain
text without reliable anchors remains searchable.

Require provenance from an independently observed source. A retry, a fork,
a forwarded copy and all descendants of one event share one vote. Require
distinct originating decisions as well as distinct roots. Exclude tool
output, agent summaries, maintenance work and downstream actions prompted
by a recall. A different event ID or a later timestamp alone proves
nothing. If independence is unknown, leave the event out of automatic
learning. Keep the provenance required to subtract a vote on withdrawal.

As an initial hypothesis, two eligible independent votes within the last
30 days admit a weak route. More recent independent votes can break ties
between weak candidates. Cap the count at four for ranking. Recompute
from still-visible roots at the query cutoff. Below two, suppress the route.
Test these settings against no automatic learning. Admit at most one extra
optional candidate per decision, with no further associative expansion.
Never displace a direct hit or required context to fit it. A weak route
cannot change confidence, infer a condition or certify a contribution.
Suspend a harmful route until reviewed, even if more votes arrive.

### Validate a proposed shortcut

An external dream can propose a route for a verified miss, including
vocabulary with no overlap. Require a trigger, target, scope, supporting
revisions, original decision and known counterexamples. Reproduce the
miss on the original snapshot to check feasibility. Keep this discovery
case out of validation. An authorized explicit link is a separate input.

1. Before a later independent decision, freeze the trigger, task class,
   comparison criteria and candidate version. On that task's snapshot run
   the current route set and a copy differing only in the proposed route.
   Give both the same request and limits. Serve only the current result.
   The copy cannot update counters, generate votes or feed the caller.
2. After the decision, compare both outputs with evidence of what was
   needed, collected independently of the candidate, such as an explicit
   correction naming the missed requirement or a withheld task rubric.
   Without a label, record an unknown. A match to the caller's final choice
   alone is insufficient.
3. A distinct labeled case that recovers missing evidence with no loss of
   required context qualifies for a reversible trial in that scope. Reject
   known counterexamples and any disclosure violation. Retain the previous
   route set. The first trial can fill one optional slot under the same
   shared cap as weak routes. It demonstrates retrieval potential only.
4. Promote within that scope only after a later trial has independently
   confirmed benefit to the decision. Keep observed and replayed effects
   separate. Missing outcomes earn no credit. Expire an inconclusive trial
   at its declared end, revert on harm and fence any route on lost support.

A route to a stable topic resolves its current value at read time. Require
evidence that the trigger still identifies that topic. A revision-specific
link ends with its target. Suspend uncertain routes on split or merge.
Never copy old credit to a new value. A blocked or erased justification
cannot influence ranking, even through counters or cached neighbors.

[Joachims et al.](https://arxiv.org/abs/1608.04468) show exposure bias
in search feedback. Their setting motivates a negative control here.
It does not establish a causal estimator for an assistant. With no reliable
outcomes, independent inputs can still change the index and weak routes. The
system cannot claim to have learned which choices helped.

## Follow one lookup through a correction

A fictional studio stores two independent notes. The catalog maps proof
`PX-17` to the winter show. The winter show requires overnight drying.
A dispatch request mentions only `PX-17`. The first hit supplies the
show name. Its distinctive terms can surface the second note without
any prior joint recall. Explain that path. If the name is too common,
the caller may have to refine. A confirmed omission can motivate a scoped
route from dispatch of this proof to the show's drying policy.

A correction changes drying to two hours starting on day 10 and arrives
on day 12. Reevaluate the policy key. A supported topic route can still
locate it, but a route to the old wording cannot recommend overnight drying.
A replay of day 11 with knowledge available then still sees the earlier
rule, subject to current permissions and erasure. Reassigning the proof to
a different show invalidates the premise of the topic route itself.

This example needs neither a fixed ontology for every note nor a permanent
edge for every pair. If a claim is unstructured, Cortex can retrieve the
text but cannot adjudicate its meaning. An authorized caller must supply the
structured correction. See [evaluation](evaluation.md#test-the-independent-design)
for the conditions under which the extra machinery is worth keeping.

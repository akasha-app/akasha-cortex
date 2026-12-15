# How memory could improve without retraining

**Design proposal.** The [initial retrieval path](recall.md) uses direct
search and one bounded step. The walk, numerical credit and decay models
below are later experiments. Keep the [Ghost control](selection.md) intact.
A change to what Cortex believes and a change to what it retrieves require
different evidence.

A [dream](dreams.md) can start with current memory alone. When independent
observations are available, the agent can also investigate missed
opportunities. A missing invocation belongs in the integration review and
supplies no evidence for changing retrieval weights.

## Represent a claim at the grain that can change

The [repeat import design](initialization.md#what-should-become-one)
separates occurrences from the memories they support. Matching vectors
can share search work even when two occurrences disagree.

Keep an observation ID for the originating event, a fragment ID for a
logical assertion and a revision ID for its exact interpretation. IDs are
opaque, unique and never recycled. A fragment contains a typed payload,
source revision and span or opaque locator, generator and version, effective
interval, recorded time, scope predicates, disclosure label and status.
Retain both event time and source modification time when supplied. Reading
an old source today does not make its contents new.

A correction to the same assertion creates a revision. A change of subject,
predicate or granularity creates new IDs with explicit lineage. For example,
split “blue proofs and envelopes” into two claims before updating proofs.
Keep the old revision for explanation, retire it from ordinary retrieval and
map feedback only where its target is unambiguous. A merge retains links to
all parents. Never copy the full credit of a parent into every child.

Track alternative justifications as sets of jointly required inputs. At
least one complete, eligible set must survive. Evaluate each set under
current permissions before combining eligible support. Flatten provenance to
originating events before counting support. A forwarded notice, its extract
and a summary share one root. Cluster correlated reports conservatively.
Unknown independence adds no corroboration bonus. A derived cycle with no
external support proves nothing. Invalidate affected descendants immediately
on withdrawal and rebuild from surviving inputs before serving them again.

| Quantity   | Question                                       | What can change it                                                                                                                        |
| ---------- | ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Confidence | How well supported is this claim here and now? | Source authority, independent support, counterevidence and correction. Begin with ordinal bands, calibrate before exposing probabilities. |
| Importance | What is the cost of overlooking it?            | Explicit stakes or a bounded task-specific rule. Reserve space for applicable critical constraints.                                       |
| Strength   | How readily should it come to mind?            | Time and verified helpful practice in a particular context. It cannot establish truth.                                                    |

Use half-open validity intervals and a separate history of when each revision
was known. Unknown dates stay unknown. Match task, subject, project, audience
and conditions explicitly. For a single-valued property, compare competing
values only in the intersection of scopes and times. An authorized scoped
exception overrides a default there. A correction must identify the target
and effective interval. Preserve unaffected slices. Equal-authority conflicts
stay visible together with a question that would disambiguate them.
A newer ingestion timestamp alone never wins.

Split claims when one can change, expire, be disputed or be disclosed
independently. Keep a condition attached if detaching it would change the
meaning. A reason for a preference is a separate claim. Losing the reason
triggers review, and only withdraws the preference if it depended entirely
on that reason. Preserve an opaque episode when splitting requires guessing.

## What changes together

The [architecture comparison](../references/cognitive-architectures.md)
suggests a split by what can be corrected independently. These are logical
roles. The storage engine can keep them in a common representation.

| Role          | Identity and update                                                    | What must survive a correction                                       |
| ------------- | ---------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Episode       | A permitted event or decision with its own origin and observation time | The evidence available at the time, subject to retention and erasure |
| Claim         | A scoped assertion with an independently revisable value               | Earlier revisions, their sources and unaffected intervals            |
| Retrieval cue | A condition that suggests a decision key or a related fragment         | Its own justification and observed benefit, if still applicable      |
| Task view     | A temporary selection of authorized revisions for this request         | Only the permitted trace needed to explain the selection             |

Keep text for nuance. Supply structured fields for any distinction Cortex
must enforce without interpretation. For example, the key can be proof
stock, the scope a particular show and copy type, and the value ivory.
Treat the scope and value as one conditional assertion. Splitting the
condition away would turn an exception into an unconditional preference.
An unparsed note can be found as text but cannot silently become a
registered constraint.

Use different operations for three superficially similar cases.

- **Duplicate.** A retry of the same source revision has no effect. An
  independently sourced equivalent assertion can add a justification.
- **Abstraction.** A reviewing agent proposes a new, independently
  addressable claim with source revisions, counterexamples and a proposed
  scope. Retain the examples. Apply the hypothesis rules below.
- **Repeated joint use.** First assemble the items together at read time.
  A validated cue may later make this cheaper. Co-use alone cannot merge
  identities. A drying note and a stock exception can be useful together
  even though either may change tomorrow.

### Generalization without wider disclosure

Disclosure scope determines who may see a claim and for what purpose.
Intersect these permissions across the inputs of each justification.
Applicability describes the situations in which a claim might hold.
An external reviewer can propose broader applicability as a tentative
hypothesis, with source revisions, proposed conditions, counterexamples
and a review deadline. Keep the original observations unchanged.

For example, two requests for a preview before a print run could suggest
a preference for previews on other jobs. Label it as tentative and ask
when relevant. It cannot override a stated preference, become a mandatory
condition, authorize an action or count as evidence for itself. At expiry
or on a counterexample, suspend it for narrowing or withdrawal. Only a
separate authorized confirmation can establish the broader claim. Recheck
support, retention and access after each source change.

After a correction, recheck cues against their targets. A cue pointing to
the stock key can resolve the new value. A cue tied to the retired revision
must stop returning it. Do not transfer that revision's learned credit to
its replacement. If this separation has no measurable benefit, retain the
[simpler representation](evaluation.md#compare-memory-units).

## Retrieve under a shared budget

Represent each relation as a separately identified directed edge with type,
endpoints, provenance, scope, validity, policy, weight and last update.
An automatically initialized link starts as a retrieval hypothesis.
Its weight has no bearing on confidence. Two endpoints may have both an explicit dependency and an inferred
association. Reverse traversal needs its own semantics and weight.
Support, contradiction, replacement and derivation control interpretation.
Only allowlisted navigable types spread positive activation. Fetch conflicts
as mandatory context, never as reinforcing votes.

For a registered decision key, retrieve its defaults and exceptions by
direct index before ranking. Evaluate each condition as true, false or
unknown. If an unknown could change the answer, request the discriminator
and keep the alternatives conditional. A missing permission always denies
access. A learned cue can suggest a key but cannot supply a missing value.
If the required lookup cannot complete, return an incomplete result.
Use ranking for discovery and optional context such as a related drying note.

### Resolve requirements discovered during retrieval

Maintain a worklist of registered keys. Initialize it from the task and
explicit request. After each discovery step, including any optional
candidate that would be returned, enqueue newly relevant keys before
finalizing the answer. A suggestion can trigger a lookup. Only authorized
structured facts and registered applicability rules can make its result
binding. A textual hint with no such rule stays advisory.

For example, a proof ID can reveal its show through a verified assignment.
If the dispatch rule requires the show's drying policy, fetch the current
policy even when the original query mentioned only the proof. If the
assignment is ambiguous, surface the missing discriminator. The caller
must not receive an unconditional dispatch recommendation.

Resolve dependencies until no relevant binding changes. Deduplicate by
key, scope, time, snapshot and known input bindings. Revisit dependents
when a binding changes. A cycle with missing input remains unresolved.
Dependency checks use the same budget and do not grant another discovery
hop. Drop optional context first. If any required check cannot finish,
return incomplete. If a correction invalidates the snapshot, restart
within the remaining budget or return incomplete.

### Candidate selection and refinement

1. Select an authorized partition and snapshot before searching. Resolve
   validity and mandatory constraints. Count bytes, elapsed time, rounds,
   candidates, edge visits and output tokens across the whole decision.
   Reserve room for caveats and disagreements.
2. Form seeds from lexical matches, structured keys, recent authorized
   task cues and optionally local vector neighbors. Normalize each channel
   by rank, then mix with fixed nonnegative shares renormalized over present
   channels. Cap repeated cues. Keep a lexical quota for rare exact names.
3. Start with [one hop](recall.md#discover-neighbors-without-a-permanent-similarity-graph).
   Compare direct lookup and, in a separate experiment, a bounded personalized walk. Let
   `s` be normalized seed mass and `P` the outgoing transition matrix after
   filtering. Start at `p = s` and iterate
   `p_next = r*s + (1-r)*transpose(P)*p` with `0 < r < 1`.
   Return dangling mass to seeds. Normalize after per-type caps, combining
   parallel weights per target with a ceiling and discounting high visible
   fan-in. Limit neighbors per node and total visits. Aggregate arrivals by
   node per step. Stop at small change, hop limit or resource exhaustion.
   A cycle can redistribute mass but cannot mint evidence.
4. Resolve newly discovered requirements before emission. Rank optional
   results with bounded activation, importance and strength terms. Preserve
   uncertainty and group shared roots to avoid filling the answer with
   paraphrases. Return the winning cues, strongest authorized paths, as-of
   time, version and any cutoff. Tie-break by stable ID. A small exact scan
   serves as a reference for approximate search.
5. Refine with a new cue or follow a selected result. Deduplicate previous
   results, retain the original budget and stop on no gain. Restart if
   policy or corrections invalidate the snapshot. Recheck before emission.
   A model's paraphrase of the first answer is no new observation.

## Learn a route, not a fact

| Event       | Meaning                                       | Permitted effect                                                          |
| ----------- | --------------------------------------------- | ------------------------------------------------------------------------- |
| Recalled    | Included in output                            | Exposure and cost only                                                    |
| Used        | Caller consulted a revision                   | Attribution candidate only                                                |
| Contributed | Evidence links a revision to a changed choice | Eligible for bounded credit after validation                              |
| Succeeded   | Outcome met a stated criterion                | Score the round, never credit all returned items                          |
| Corrected   | Authorized replacement or rejection           | Invalidate wrong content immediately, review implicated routes separately |
| Missed      | An eligible useful revision was absent        | Diagnose the stage and propose a repair                                   |

Record a round ID, source of feedback, task class, cue features, ranked
revision IDs, selected paths, policy version and outcome time. Minimize
retention of raw queries. Deduplicate by originating decision and target.
Require trusted attribution such as explicit confirmation or an independently
scored paired replay with and without the item. Caller self-report alone is
weak. Missing feedback is unknown. Do not infer harm from non-use.

For a verified miss, reconstruct eligibility at decision time. If the item
did not exist, record a coverage gap. If blocked, leave the boundary intact.
If present but unseeded, test a scoped cue alias. If reached but cut off,
test a ranking change. If shown but ignored, investigate the caller.
In the studio, a confirmed miss can link “gallery sample” to a drying
note inside the relevant task. It cannot make all samples white.

Start with [indexed observations and explicit repairs](recall.md#what-survives-a-request).

### Optional experiment with graded weights

Test sparse cue-to-fragment links before learning general graph weights.
Create a candidate from a validated miss or attributed contribution.
For each independent decision, distribute at most one unit of credit across
the demonstrated paths. With decayed positive and harmful credit `g,b`,
try a signed adjustment `(g-b)/(k+g+b)` for positive prior mass `k`.
Shrink toward the fixed baseline, clip the resulting navigable weight to
a nonnegative range and cap each source's influence. Verified harmful
routing weakens a link. Factual contradiction follows the separate evidence
path. Co-retrieval, repeated reads,
replay and generated summaries provide zero credit. Compare against a frozen
policy on held-out tasks to detect popularity loops and selective feedback.

For a numerical example, take `k = 3` and a new scoped cue. One verified
repair gives `g = 1, b = 0` and adjustment `+0.25`. Replaying the same
repair fifty times leaves it unchanged. After one half-life, `g = 0.5`.
An independently verified harmful match now gives `b = 1` and adjustment
`-0.5 / 4.5`. With a zero baseline the route is inactive. The underlying
claim and its confidence have not changed. These numbers illustrate the
update, not a calibrated threshold.

For lazy decay, evaluate a stored trace `x` as
`x * 2^(-max(0, elapsed)/half_life)` at read time. Materialize once on a
qualifying update, then add its bounded increment. Use separate half-lives
for strength and route credit. Deduplicate delayed events and discount from
their actual time, rebuilding in event order after corrections. Compare
with a power-law sum and no decay. Never decay explicit validity, unresolved
obligations or importance by accident.

## Remember what has not happened

Represent an intention as a condition, relevant window, timezone, owner,
completion evidence and state. Index open questions by missing evidence
and review time. A caller can ask what is due or newly relevant. Deduplicate
by occurrence, distinguish acknowledgement from completion and surface
overdue uncertainty. A quiet machine cannot guarantee a timely reminder.

An expectation records a baseline, tolerance, observation source and
coverage watermark. Flag a change only after adequate coverage and a
grace period. A missing feed means unknown. A deviation opens a question,
never silently replaces a preference. Test recurring events across clock
changes and exceptions that expire while an issue remains open.

## Consolidate outside the request

Start with a [short dream](dreams.md). The external agent reorganizes
one neighborhood using what it can see now. A current association may be
changed without knowing how it arose. Later experience can reshape the
result again. A graph edit needs neither an inverse nor a prediction of
its numerical benefit.

Try retrieval changes freely within delegated scope. For example, connect
two shows to a question about paper color. A shared cue need not promote
a guessed color to a standing instruction. Preserve applicable conditions
and independent origins when combining memories. Structural validation
cannot establish semantic equivalence.

Ordinary reads do not train the store. Credit assignment, decay, staged
replay and the other mechanisms above are independent experiments. Compare
each with repeated direct edits before making it part of the loop.

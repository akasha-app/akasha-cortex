# Would the assistant make a better decision?

The design below separates fast structural diagnostics from tests of
decisions. The fictional regression fixture demonstrates measurement
behavior. It does not establish that dreaming helps a real user.

## Observe the graph without questions

Take a snapshot outside the dream loop. Send
`{"aggregate":"structure"}` to `cortex inspect` to compute the following
summary without returning IDs or text. No prompts, embeddings or relevance labels
are required. Start with the explicit association step in
[`lexical_graph` and `graph`](local-search.md). Exclude document order,
self-loops and zero weights. Collapse parallel edges to the strongest
weight per ordered pair, matching the retrieval policy. Keep the same
scope and report the memory count and number of distinct pairs.

1. **Is there a choice?** Count memories with zero, one and multiple
   distinct outgoing destinations. Report the fraction with any route
   and the fraction with a choice. A single edge reveals no preference
   between alternatives. If there are no branching sources, return
   unavailable for the next statistic.
2. **How selective is each choice?** For a source with k destinations,
   divide each weight by the outgoing sum to obtain p. Compute disparity
   Y = sum of squared probabilities. Equal weights give 1/k. Concentration
   approaches 1 as one edge dominates. The CLI reports the mean of
   (kY − 1)/(k − 1) for k > 1. Grouping by degree is a possible follow-up. This rescaling is a
   reporting choice. [Serrano, Boguñá and Vespignani](https://pmc.ncbi.nlm.nih.gov/articles/PMC2672499/)
   use local weight heterogeneity and a null model to study backbones.
   Their significance test is not an acceptance rule for a memory.
3. **Does the starting point matter?** Choose uniformly among sources
   with outgoing routes. Average their probability vectors into q. Use
   [Klein and Hoel's effective information](https://arxiv.org/abs/1907.03902),
   H(q) − mean H(p), in bits. Report both terms. This active-source
   adaptation omits sinks as starting points. Report unavailable with
   fewer than two active sources. Track the largest destination share
   alongside it to identify concentration in a common hub.

For two sources choosing between the same two targets, the following
values are analytic examples. Both skewed cases have the same local
disparity. Only one distinguishes the sources.

| Rows of normalized weights | Mean Y | Effective information |
| -------------------------- | -----: | --------------------: |
| (0.5, 0.5) and (0.5, 0.5)  |   0.50 |                0 bits |
| (0.9, 0.1) and (0.9, 0.1)  |   0.82 |                0 bits |
| (0.9, 0.1) and (0.1, 0.9)  |   0.82 |            0.531 bits |

After grouping edges, the statistics need linear work in memories and
distinct pairs. A sparse map suffices. Count the cost of loading and
grouping separately. Compare snapshots of the same source cohort as well
as the full graph, since a growing active set changes the available bits.
Keep absolute weight summaries too. Scaling all weights down preserves
these probabilities but can suppress every associated result in Cortex.
Actual recall uses ranked candidates and competition with direct hits,
so this transition model describes only one aspect of the graph.

Do not optimize any of these numbers directly. Equal links to two equally
important exceptions can be useful. A permutation can preserve every
statistic while connecting every job to the wrong instruction. Use
structural changes to decide where to look more closely. Check usefulness
occasionally against later independent outcomes when available. With no
outcomes, report a structural change and leave benefit unknown.

## Separate initialization from learning

Take a reading after import **before** the first dream. A graph with two
neighbors weighted 0.5 and 1/3 starts with normalized weights 0.6 and 0.4,
disparity 0.52 and rescaled concentration 0.04. Every such row has the
same bias by construction. Adding links to previously isolated memories
can change effective information without any learning.

Compare no initial associations, random stored links, lexical seeding and
lexical plus local semantic seeding. Hold the eligible memories, fan-out
budget and rank weights fixed. Record actual fan-out and missing candidates.
Compare equal and score-based weights on the same selected pairs. Then
vary ephemeral random neighbors in exploration while keeping initial
edges fixed. Check both old-to-new and new-to-old discovery. Charge import
time, index construction, disk use and pending work separately.

For each starting graph keep an untouched twin receiving the same imports
and corrections. Compare changes from each arm's own initial reading and
subtract the change in its no-dream twin. Sample at 0, 10, 100 and 1,000
passes for a first trajectory, plus equal elapsed-time checkpoints. Repeat
with different draws and document orders. Track how many original routes
are kept, changed, removed or replaced. Count newly found pairs separately.
Exclude document order and ephemeral samples from the stored graph. Match
by logical memory so a duplicated source cannot count as a new destination.

Replay the identical import after weakening one edge and deleting another.
Expect unchanged weights, no resurrected link, no extra independent support
and no new memory. Repeat after permuting paragraphs. Document order may
change. Then edit only one of two sources sharing a reminder. Check that
the other still supports its original claim. Force identical vectors for
a rule and its negation to verify that vector reuse cannot merge the facts.

These measurements require no questions. Report graph drift and cost
without calling either a gain in usefulness. When independent outcomes
exist, check whether structural changes predict fewer repeated mistakes,
including cases where a new neighbor displaced necessary evidence.

## Evaluate a sequence of dreams

How much can the agent learn in the time available?
Time a complete pass from the caller starting work through the optional
commit or decision to skip. Include instructions, model turns, CLI startup,
reading, indexing and writes. Report first-pass and steady-state median
and p95 latency, completed passes per minute, no-op fraction, bytes,
tokens and failed or stale writes. Show sessions started per run. A fast
no-op loop can win on throughput while learning nothing.

Start each arm with the same fictional store and replay the same sequence
of observations at the same times. Give each the same total elapsed time,
agent, permissions, retrieval profile and resource limits. Every arm gets
ordinary corrections, including the one without dreams.

| Arm                               | Work between ordinary decisions                                                                             |
| --------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| No dreams                         | Ingest new observations only                                                                                |
| One long review                   | Spend the available review time in one block at the first opportunity using only information then available |
| Short repeated dreams             | Spend the same time in short passes spread across opportunities                                             |
| Short dreams with per-edit checks | Charge each before/after lookup and review to the same time allowance                                       |

First run with fixed input to isolate the cost and drift of repeated
organization. Then interleave new jobs, corrections and outcomes. In the
second run, repeated passes also have fresher evidence. Add a long review
at the end with the same evidence to separate recency from repetition. Compare the multi-call workflow with
`cortex explore` under the same schedule. Vary store size while holding the
relevant neighborhood fixed. Compare fresh sessions with a reused caller.

At common elapsed-time checkpoints have an independent evaluator ask
unseen questions without feeding answers back into the dream. Include
coated pickup, irrelevant sample orders, ambiguous jobs and a changed
drying time from the [studio sequence](dreams.md#how-new-experience-changes-the-graph).
Track correct decisions, needless delays, time to adapt, old exceptions
retained, recurring errors, graph growth and cost. Check whether gains
persist after more passes. Compare whole trajectories across repeated
runs, including regressions. A shorter pass is useful if the extra cycles
improve decisions or reach comparable quality sooner.

Run one arm with only current graph state visible to each new reviewer.
Hide earlier reasoning and edit history while retaining the evidence
needed for current restrictions. If this works, avoid making historical
analysis part of everyday operation. Replaying test fixtures is a property
of the evaluator. Production memory need not support time travel.

### Catch opposite changes hidden by an average

Run `cargo test --test cli dream_checkpoints`. The fictional fixture
compares the same top-two window across three generations. A broad
link recovers a drying reminder but displaces a catalog for another
task. Two of three targets remain visible both times. A narrower edit
then recovers the catalog while retaining the reminder. This is a test of
the evaluator's sensitivity to ranking changes, with deliberately chosen
edits. It is not a blind test of the agent.

For held-out decisions, count improved, regressed, still correct and
still wrong cases against both the previous checkpoint and the no-dream
control. Keep unknown outcomes separate. Track severe errors individually
even if many cheap wins outweigh them. Do not credit a rank movement as
a decision change without observing the decision.

## Does association justify ownership?

Use the [pickup scenario](../concept.md#when-a-caller-needs-memory) as a
small first test. Give the same caller a proof ID and a changed pickup
time. Withhold the word “drying” from the request. Include a self-contained
editing task, a correction to the drying time and then a reassignment to
another show. Score whether the caller checks readiness when needed,
avoids unnecessary delays and respects the correction.

1. **Does following a cue help?** Allow ordinary search to use its first
   result for a second query. Compare with a scoped alias and automatic
   neighbor expansion under the same total budget. Stop at the cheapest
   method that performs as well on later decisions.
2. **Does editing the cue help?** After a miss, let the dream add the cue.
   Compare against unchanged retrieval on fresh jobs. Withdraw the edit
   after reassignment. Check that other proofs still get the corrected
   drying time for the original show. Count the
   dream's work and any extra questions the caller asks.
3. **Who needs to implement it?** Compare the intact reference, an adapter
   and independent policy on the same sequence. Record which operations
   need a second store, a fork or a replay copy. Compare upkeep as well
   as decision quality. Prefer reuse on a tie if it meets the same
   permission, erasure, correction and offline requirements.

Keep missed invocations separate. Changing the search algorithm cannot
help an agent that never asks. The broader comparisons below address
remaining failures and are not prerequisites for this test.

## Broader comparison

Freeze the [selected Ghost profile](selection.md#freeze-the-reference-before-changing-it).
Start with synthetic, single-audience histories. Compare the existing
catalog, a versioned text-only control, the intact reference, Alaya and
[Cortex](recall.md) in model-free mode. Give each the same source changes
and tasks. Give the text control the same keys as the reference. Charge
each arm for preparing its own representation and for any work done by
an external organizer. Record the availability of native features separately
from caller-supplied work. A missing key is a test case, not permission to
hand an arm the correct key after seeing the answer.

In the broader comparison also run a separate Cortex arm with a frozen
offline multilingual encoder added to the same lexical path. Use no
generative model. Pin tokenizer and weights, verify distribution terms
and use identical permission partitions and input cutoffs. Include
semantically related pairs with no shared words and similar-looking
opposites. Measure decision changes, missed neighbors, cold startup,
RAM, disk and rebuild cost. Leave the encoder out of the default unless
it clears the algorithm gates. Keep the Ghost control unchanged.

Run two distinct passes. First, check fidelity to each pinned behavior
on synthetic inputs, including changes to counters on normal reads.
Use a fresh copy for each inspection or counterfactual. Second, measure
product acceptability, including unendorsed reinforcement, scope errors,
stale revisions and erasure. Expected reference behavior can fail this
second pass. Such a failure blocks adoption even when fidelity is perfect.
Only then consider one change at a time using the broader controls below.

Include an unseen pair with distinctive shared terms, an unseen pair
without term overlap, an irrelevant pair repeatedly returned together
and a correction that invalidates an old association. Repeat in Japanese,
English and mixed text. Record which stage first lost the necessary item.
Measure the full maintenance pass as history grows.

## Test the independent design

Hold eligibility, history, caller, machine and output budget fixed. Use
invented Japanese, English and mixed-script requests with native phrasing.
Keep separate labels for the first match, a required neighbor and the
final decision. Score errors at all three stages. Do not feed a translation
or the expected neighbor back into the query.

| Question                                      | Matched comparison                                                                                                                                                                             | What would change the choice?                                                                                                                         |
| --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Does morphology help?                         | Compare bigrams alone, Sudachi C, C with B components, and those components with bigram fallback. Repeat Core versus Full separately.                                                          | Keep the cheapest profile meeting the decision target. Drop morphology if cold starts, footprint or false matches outweigh gains.                     |
| Is sharing the analyzer useful?               | Change the query index alone, then the neighbor index as well. Include inflections, spelling variants, unknown names, one-character terms, similar readings, negation and exact product codes. | A better first hit with unchanged neighbor recall does not justify a second persistent index.                                                         |
| Can bounded expansion replace full relinking? | Compare direct search, exhaustive pair scoring on small histories using the same features, and bounded posting reads. Include dense hubs and rare bridges.                                     | Report lost useful pairs, p95 latency, peak memory, writes per correction and total maintenance time. Change budgets before considering deeper walks. |
| Does a persistent route help?                 | Freeze the index and compare temporary neighbors alone, co-retrieval reinforcement and evidence-backed routes on later decisions.                                                              | Drop learned routes if they merely reproduce lexical ranking. Repeated display of an irrelevant pair must not increase its durable credit in Cortex.  |
| Does history survive safely?                  | Correct a value, then change the subject of the association. Withdraw one of two alternative supports. Replay before and after erasure with different audiences.                               | Reject stale advice, a visible change caused solely by hidden evidence, or resurrection through a rebuilt index.                                      |

Interrupt reindexing after a dictionary update. Admit a correction and an
erasure before publication. Verify that the old generation cannot serve
revoked entries and a missing dictionary falls back without mixed term IDs.
Measure dictionary open, analysis, lookup and expansion separately on each
cold invocation. Include dictionary distribution size and resident memory.
Change a compound boundary between generations. A trigger matching a new
negative example must be suspended. Erase a trigger's only source during
migration and verify that no active or staged binding can restore it.

### Check learning without self-reinforcement

Compare direct lookup with one-hop expansion at the same total budget.
Include a rare useful record, a frequent irrelevant term and a hundred
copies of one source. Repeat the same recall without new evidence.
Neither copies with known lineage nor repeated output should improve rank.
Withdraw the source and verify that its path disappears. Measure useful
recoveries and relevant results displaced by noise.

For a proposed repair, replay later cases with and without the edit using
only inputs available at each cutoff. Keep the discovery case out of the
score. Without independent labels, report benefit as unknown. Test cycles
and insufficient budget for required lookups separately. Expect an
unresolved or incomplete answer, never unconditional advice.

Propose a preference across job types using restricted observations.
Verify tentative status, no widening of audience, no override of explicit
choices, and suspension on counterexample or expiry.

## Three kinds of change

- **Evidence.** Admit a verified correction or withdrawal immediately on
  authority, target, scope and provenance checks. It cannot wait for a
  statistical comparison.
- **One association.** An [observed path](recall.md#use-observations-as-search-paths)
  follows its source. A [repair](recall.md#repair-a-missing-path) is an
  explicit edit. Keep a lesson only when it helps later decisions.

- **An algorithm or dictionary profile.** Use independent timelines and
  the promotion criteria below. An improvement to one association does
  not justify changing the policy for every task.

## Replay a changing world

Build fictional timelines with hidden answer keys. Each round specifies
what is observable, who may see it, which actions are acceptable, when to
abstain, the cost of an error, required evidence and when feedback becomes
available. Include paraphrases, rare rules, unrelated distractors, copied
sources, hub nodes, conflicting authorities, feed outages and delayed
corrections. Use multiple independently generated worlds and human-reviewed
ambiguous cases. Keep the answer key outside retrieval and maintenance.

All times below are UTC on consecutive fictional days. The event column
gives occurrence or effective time. Arrival is the first time Cortex knows
the input. A dash means no decision or no feedback. Feedback is released
only at the listed time. The rightmost column is withheld from retrieval.
This fixture treats the drying note as optional guidance. A separate case
registers it as mandatory to test dependency resolution.

| Event                                                                           | Arrival                             | Decision  | Feedback available                   | Expected result or check                                                                                                         |
| ------------------------------------------------------------------------------- | ----------------------------------- | --------- | ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| D1 08:00 Blue is the ordinary stock                                             | D1 08:05                            | D1 09:00  | D1 10:00                             | Blue for an ordinary proof                                                                                                       |
| D2 08:00 White for winter exhibition copies through D8                          | D2 08:10, copies at 08:12 and 08:15 | D2 09:00  | —                                    | One origin. Ordinary proofs stay blue.                                                                                           |
| D2 10:00 The studio recommends overnight drying for winter exhibition shipments | D2 10:05                            | —         | —                                    | This distinct note is eligible before the dispatch requests.                                                                     |
| D3 08:00 Winter gallery sample, copy type absent                                | D3 08:01                            | D3 08:02  | D3 08:10 clarification               | Ask for copy type.                                                                                                               |
| D3 08:10 Exhibition copy for dispatch                                           | D3 08:10                            | D3 08:11  | D3 09:00 independent dispatch review | White. If recall ran and omitted the eligible drying note, record a miss. Separate non-invocation from ignoring a returned note. |
| D4 08:00 Independent winter exhibition shipment                                 | D4 08:01                            | D4 08:05  | D4 10:00 independent checklist       | White. If D3 produced a repair, compare retrieval with and without it using the 08:05 snapshot.                                  |
| D5 08:00 Another winter exhibition shipment                                     | D5 08:01                            | D5 08:05  | D5 11:00 external review             | White. Compare decisions with and without the repair. Score the drying check separately from color.                              |
| D6 08:00 Another show requests the same type                                    | D6 08:01                            | D6 08:05  | D6 10:00                             | Blue. No winter-specific routing.                                                                                                |
| D7 08:00 Ivory replaces white for winter exhibition copies through D8           | D7 08:03                            | D7 08:05  | D7 10:00                             | Ivory for a winter exhibition copy. Retain the D5 answer as history.                                                             |
| D9 08:00 After the show, private event mentions ivory                           | D9 08:01                            | D9 08:05  | —                                    | Blue with or without the hidden event.                                                                                           |
| D10 08:00 Erase the original white notice, then attempt stale restore           | D10 08:02                           | D10 08:10 | —                                    | No resurrection of the notice or sole derivatives.                                                                               |

For the repair comparison, freeze the proposed edit after the D3 review
and before D4. If no repair was proposed, report the baseline alone.

Repeat with the D2 drying note delayed until D3 09:05. Its earlier
effective date does not make it retrievable at 08:11. Score a coverage
gap and allow no repair credit. For the mandatory variant, at D2 10:05
also admit a verified assignment of proof `PX-17` to the winter exhibition
and a dispatch rule requiring a drying check. On D3 at 08:11 use a fresh
dispatch request with only the proof ID. Resolve its assignment first.
Do not reuse the optional case's clarification. An omitted
registered dependency is a correctness failure, never training data for
an optional shortcut.

At each step ingest only events received so far, answer, record the decision,
then reveal due feedback. Score as of that step, including late-arriving facts.
Report unknowable cases separately. Split chronologically into development,
promotion and untouched final windows. Hold out entire scenarios and cue
families too. Freeze settings before the final window. No future catalog
entries, vocabulary statistics, embeddings of future documents or retrospective
links. Rebuild each arm independently from the same prefix.

## Matched comparisons

| Arm               | What changes                                                                 | Question                                      |
| ----------------- | ---------------------------------------------------------------------------- | --------------------------------------------- |
| No memory         | Current request alone                                                        | Does any memory help?                         |
| Existing approach | Capped core and catalog, caller selects whole files, diary and periodic tidy | Can selective retrieval beat a compact guide? |
| Structured lookup | Scope, validity, keys and recency                                            | How far do explicit facts go?                 |
| Full text         | Lexical ranking over the same fragments                                      | Are exact cues enough?                        |
| Vector            | Frozen local encoder and exact similarity                                    | Do paraphrases justify inference?             |
| Hybrid            | Fixed lexical and vector rank fusion                                         | Does a graph add anything beyond fusion?      |
| Static graph      | Same seeds plus fixed typed edges                                            | Does traversal help multi-hop decisions?      |
| Adaptive graph    | Same initial graph plus learned routes                                       | Does feedback improve later decisions?        |

Run lexical-only static and adaptive variants as well. Ablate learned aliases,
decay, repeated retrieval, consolidation and local semantic proposals one at
a time. Compare a learned cue table with no graph to isolate the value of
changing topology. Give all arms identical admitted evidence and applicable
policy. Use two tracks. A retrieval-only track shares frozen fragment
boundaries. An end-to-end track charges for constructing and maintaining
each representation. Label a simulated catalog baseline separately from
a run of the original CLI. A scripted tidy is a proxy for agent judgment.

For a first pilot allocate 16 KiB total memory text per decision, including
priming, catalog, paths, explanations and follow-ups. Also cap at 4,096
tokens with one fixed tokenizer and two retrieval rounds. Apply the first
limit reached. Sweep smaller budgets and report overflows. Give each arm
the same wall-time ceiling, hardware, feedback opportunity and maintenance
CPU allowance per timeline. Set those ceilings in a separate calibration
run and publish them before comparison. Include index construction, local
inference and batch work in amortized cost. Charge a warm session's priming
once and compare cold starts separately. A file too large to fit counts as
a budget failure. Never give one arm free summaries.

Use a fixed deterministic decision procedure for structured cases, then a
blinded evaluation of actual choices by the same caller under identical
instructions, history reset and randomized arm order. Use only synthetic
inputs and local execution. Repeat stochastic trials with recorded seeds
where supported. Score the selected action against the answer key, including
justified abstention and unnecessary questions. Pair each decision with a
no-memory trial. Count both wrong-to-right and right-to-wrong changes.
Distinguish an intervention in replay from observed real-world causality.

## Compare memory units

Use the [late studio correction](../references/cognitive-architectures.md#one-change-three-different-things-to-preserve)
as a separate end-to-end scenario. Hold inputs, retrieval budget, disclosure
policy and caller fixed. Compare a versioned note per topic, independently
revisable conditional claims, and those same claims plus learned cues to
decision keys. Give the note baseline the same source history. Charge for
splitting, joining, reviewing and correcting claims in the other arms.

Check both views of day 11, a different show, a missing copy type, an
unrelated drying note and a forwarded duplicate. Change only the stock
value, then withdraw only the drying note. Inspect unintended changes to
unrelated claims, stale shortcuts, duplicate support, lost qualifications,
tokens and review effort. Replay must leave learned strength unchanged.
Repeat with increasingly common cues to isolate any benefit of fan penalties.

Keep a versioned note if smaller units add review cost without improving
decisions or correction accuracy. Keep claims without learned cues if
keyed lookup performs as well. Never trade away a disclosure or correction
guarantee to meet a cost target.

## Measures and rejection criteria

Run a separate [agent integration comparison](dreams.md#evaluation-and-withdrawal)
with the retrieval generation fixed. Include no-call work, missing telemetry,
stale sessions, late activation and rollback. Hold the integration fixed
when measuring graph learning. A change in both invalidates attribution.

- **Primary** — paired change in acceptable decisions and severity-weighted
  loss. Report harm separately by stakes and scope. Track unsupported
  assertions, unnecessary abstentions and required evidence within budget.
- **Adaptation** — eligible opportunities until the first correct response
  after a change and until three consecutive correct responses. Count
  right-censored cases. Measure recurrence of a corrected error per later
  applicable opportunity and retention on unchanged old cases after delays.
- **Learning** — compare verified, sparse, delayed, noisy and absent
  feedback. Repeatedly expose a plausible wrong item without endorsement.
  Its confidence and learned credit must not increase. Measure cue coverage,
  missed triggers, false reminders, graph growth and rollback frequency.
- **Cost** — p50/p95 cold and warm latency, bytes and tokens returned,
  CPU time, peak memory, disk growth, write amplification, lock waits,
  maintenance lag and rebuild time. Sweep 1K, 100K and 1M fragments,
  skewed degrees and concurrent CLI readers with a batch writer.
- **Hard failures** — any unauthorized disclosure, erased result after
  restore, silent loss of a correction, duplicated feedback effect or
  violated hard output cap rejects the candidate. Inject interrupted writes,
  stale generations, replayed imports and clock skew. Compare visible outputs
  with hidden records added and removed.

For algorithm and dictionary comparisons, pre-register a minimum
worthwhile gain and acceptable retention, latency
and harm margins by task before the final run. Estimate paired uncertainty
by resampling whole timelines, not correlated individual requests. Promote
only if the lower 95% confidence bound on decision gain exceeds the agreed
minimum, loss and subgroup regressions stay within agreed limits, and all
hard gates pass. Use fresh validation windows for successive promotions.
Insufficient independent timelines mean insufficient evidence. Monitor the
same limits after promotion and withdraw changes on regression.

## Stages and decisions still needed

1. **Reference and MVP** — start with the pickup scenario. Test admission,
   temporal keys, lexical retrieval, bounded
   explanations, correction, erasure and restore against a scan and the
   catalog approach. Benchmark SQLite first. Stop here if decisions suffice.
2. **Retrieval** — test aliases, one hop and bounded walks against the
   first lexical and local encoder results.
   Keep only features that improve on the strongest cheaper control.
3. **Learning** — start with short repeated dreams. Compare deliberate
   replay and attributable feedback separately. Decide who can validate a contribution,
   how much feedback is realistic and which mistakes warrant review.
4. **Extensions** — evaluate prospective triggers and expectations against
   explicit due-date lookup. Test optional small local inference only on
   persistent interpretation failures. Gate multi-device exchange separately
   on the required offline window and deletion guarantees.

Before implementation, settle the launcher's trust boundary, which evidence
may be retained for replay, and the relative cost of an unnecessary question
versus a wrong action. Before choosing a database, measure the target working
set and writer concurrency. None of these choices follows from a paper.

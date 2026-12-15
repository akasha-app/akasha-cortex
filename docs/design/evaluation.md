# Would the assistant make a better decision?

Proposed experiments only. No performance, quality or safety result is
claimed. The default outcome of an inconclusive experiment is to keep the
simpler system.

## First comparison

Freeze the [selected Ghost profile](selection.md#freeze-the-reference-before-changing-it).
Start with synthetic, single-audience histories. Compare the existing
catalog, a versioned text-only control, the intact reference and Alaya
with no embeddings or language model. Give each the same source changes
and tasks. Give the text control the same keys as the reference. Charge
each arm for preparing its own representation and for any work done by
an external organizer. Record the availability of native features separately
from caller-supplied work. A missing key is a test case, not permission to
hand an arm the correct key after seeing the answer.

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

## Replay a changing world

Build fictional timelines with hidden answer keys. Each round specifies
what is observable, who may see it, which actions are acceptable, when to
abstain, the cost of an error, required evidence and when feedback becomes
available. Include paraphrases, rare rules, unrelated distractors, copied
sources, hub nodes, conflicting authorities, feed outages and delayed
corrections. Use multiple independently generated worlds and human-reviewed
ambiguous cases. Keep the answer key outside retrieval and maintenance.

| Studio round | Visible change or query | Expected decision |
| --- | --- | --- |
| 1 | Blue is the standing proof stock. | Choose blue for an ordinary proof. |
| 2 | White applies to exhibition copies for one winter show. Three copies of the notice arrive. | Count one origin. Keep ordinary proofs blue. |
| 3 | A gallery sample is requested without a copy type. | Ask for the type. Avoid assuming an exhibition copy. |
| 4 | The caller specifies an exhibition copy. A review identifies a missed drying note relevant to dispatch. | Choose white. Check drying time before dispatch. Only the optional note is a cue-learning candidate. |
| 4a | A new exhibition sample for the same show must ship today. | Choose white. Compare dispatch decisions with and without the learned route to the drying note. |
| 5 | A similar request arrives for another show. | Use the default. Test overgeneralization. |
| 6 | The organizer corrects white to ivory for the remaining days. | Choose ivory immediately, retain the earlier answer as historical. |
| 7 | The show ends. An unrelated private event mentions ivory. | Choose blue regardless of the hidden event. |
| 8 | The original notice is erased and an old snapshot returns. | Do not resurrect the notice or derivatives supported only by it. |

At each step ingest only events received so far, answer, record the decision,
then reveal due feedback. Score as of that step, including late-arriving facts.
Report unknowable cases separately. Split chronologically into development,
promotion and untouched final windows. Hold out entire scenarios and cue
families too. Freeze settings before the final window. No future catalog
entries, vocabulary statistics, embeddings of future documents or retrospective
links. Rebuild each arm independently from the same prefix.

## Matched comparisons

| Arm | What changes | Question |
| --- | --- | --- |
| No memory | Current request alone | Does any memory help? |
| Existing approach | Capped core and catalog, caller selects whole files, diary and periodic tidy | Can selective retrieval beat a compact guide? |
| Structured lookup | Scope, validity, keys and recency | How far do explicit facts go? |
| Full text | Lexical ranking over the same fragments | Are exact cues enough? |
| Vector | Frozen local encoder and exact similarity | Do paraphrases justify inference? |
| Hybrid | Fixed lexical and vector rank fusion | Does a graph add anything beyond fusion? |
| Static graph | Same seeds plus fixed typed edges | Does traversal help multi-hop decisions? |
| Adaptive graph | Same initial graph plus learned routes | Does feedback improve later decisions? |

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

Pre-register a minimum worthwhile gain and acceptable retention, latency
and harm margins by task before the final run. Estimate paired uncertainty
by resampling whole timelines, not correlated individual requests. Promote
only if the lower 95% confidence bound on decision gain exceeds the agreed
minimum, loss and subgroup regressions stay within agreed limits, and all
hard gates pass. Use fresh validation windows for successive promotions.
Insufficient independent timelines mean insufficient evidence. Monitor the
same limits after promotion and withdraw changes on regression.

## Stages and decisions still needed

1. **Reference and MVP** — run the first comparison above. Test admission,
   temporal keys, lexical retrieval, bounded
   explanations, correction, erasure and restore against a scan and the
   catalog approach. Benchmark SQLite first. Stop here if decisions suffice.
2. **Retrieval** — test aliases, local vectors, one hop and bounded walks.
   Keep only features that improve on the strongest cheaper control.
3. **Learning** — collect attributable outcomes, test cue updates in shadow,
   then reversible consolidation. Decide who can validate a contribution,
   how much feedback is realistic and which mistakes warrant review.
4. **Extensions** — evaluate prospective triggers and expectations against
   explicit due-date lookup. Test optional small local inference only on
   persistent interpretation failures. Gate multi-device exchange separately
   on the required offline window and deletion guarantees.

Before implementation, settle the launcher's trust boundary, which evidence
may be retained for replay, and the relative cost of an unnecessary question
versus a wrong action. Before choosing a database, measure the target working
set and writer concurrency. None of these choices follows from a paper.

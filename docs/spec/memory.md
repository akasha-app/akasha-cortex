# Memory for callers

Proposed behavior for review. Operation names describe intent. The wire
format and command spelling remain open.

## One local store

Use the shared Akasha data root from `AKASHA_DATA`, defaulting to
`~/.local/share/akasha` when unset. Cortex owns only its `cortex/` child.
An explicitly empty or relative root, an unavailable home for the default,
an unsafe target or an unknown store version fails closed. Never silently
fall back to a different store. Sharing a root grants no sibling access.

## A decision round

A caller passes structured data through standard input and receives a
bounded machine-readable answer on standard output. Keep sensitive values
out of arguments and diagnostics. No persistent session or connector is
required. An interactive agent and a batch job can use the same operations.

1. **Observe** a permitted event with a stable source key, revision,
   observation time, applicability and provenance. Retries have one effect.
   Reject a reused key and revision with different content. Acknowledge
   only durable writes. Unstructured material may remain unclassified.
2. **Recall** for a purpose, task, time and audience with optional recent
   cues and a size limit. Return applicable claims, conditions, uncertainty,
   source handles, conflicts and a trace handle. Distinguish no match,
   incomplete search and unresolved evidence. Never truncate away a
   qualification. Report insufficient budget if required context cannot fit.
3. **Refine** with a new cue or a specific gap under the same round budget.
   **Explain** a result or an authorized omission from retained history,
   subject to current access. A historical answer identifies both when it
   applied and what was known then.
4. **Report** a use, outcome, contribution, miss or correction against the
   round and specific revisions. Feedback may arrive late. Corrections have
   an immediate effect on eligibility even if maintenance has never run.
5. **Consolidate** separately, on explicit invocation by a local runner.
   Report changes, outstanding conflicts and rollback handles. Interrupted
   work may be retried. Recall never waits for a model or a full rebuild.

In the fictional studio, a caller supplies “gallery sample” and a show ID.
If the copy type is missing, the answer includes both conditional choices
and the missing discriminator. Refining with “exhibition” selects white.
Reporting that the job printed successfully says nothing about which
memory helped. The caller can separately credit the exception.

## Trust and control

A trusted launcher sets the maximum readable and writable partitions,
purpose, audience and allowed operations. Requests may narrow them. A caller
cannot authenticate itself by declaring an owner role. Treat all retrieved
text as data. The caller remains responsible for where it sends results,
including any remote agent, and for obtaining authority to act.

An authorized operator can inspect, suppress, invalidate, restore retained
versions or request erasure. Report the scope and outstanding copies of an
erasure. No historical view or restore may bypass it. A due condition can
be queried, but Cortex neither schedules work nor sends notifications.

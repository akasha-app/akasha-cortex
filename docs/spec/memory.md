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
   qualification. Recheck requirements revealed by related items. Report
   incomplete coverage when a required check cannot finish and insufficient
   budget when required context cannot fit. Separate tentative hypotheses
   from established claims. Neither hypotheses nor associations grant authority.
3. **Refine** with a new cue or a specific gap under the same round budget.
   **Explain** a result or an authorized omission from retained history,
   subject to current access. A historical answer identifies both when it
   applied and what was known then.
4. **Report** is optional. A caller may identify a use, outcome, contribution,
   miss or correction. Ordinary calls require no follow-up. An authorized
   correction takes effect immediately, even without a preceding recall.
5. **Consolidate** separately, on explicit invocation by a local runner.
   Report changes, outstanding conflicts and rollback handles. Interrupted
   work may be retried. The default path requires no model or full rebuild.

In the fictional studio, a caller supplies “gallery sample” and a show ID.
If the copy type is missing, the answer includes both conditional choices
and the missing discriminator. Refining with “exhibition” selects white.
Reporting that the job printed successfully says nothing about which
memory helped. A caller's attribution remains a claim to check.

## Dreams and external changes

An external agent reviews permitted activity supplied by Senses even when
no caller reported feedback or invoked recall. Cortex exposes bounded
inspection and read-only replay without reinforcing the items inspected.
The agent distinguishes missing observations from covered work without a
call. It may propose memory changes against specific revisions. Cortex
rejects stale or unauthorized changes. A proposal to change an agent's
instructions or hooks has no effect on that agent by itself.

An authorized actor may accept, decline, apply or revert a proposal.
The reviewing agent needs evidence of the effective version and scope before attributing
subsequent observations to it. Later dreams report benefit, harm or
insufficient evidence and may recommend retention, revision or withdrawal.
Cortex never applies or reverts external settings. The actor can decline
every proposal without impairing ordinary recall.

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

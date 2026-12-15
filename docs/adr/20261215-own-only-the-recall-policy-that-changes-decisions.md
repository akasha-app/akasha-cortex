# Own only the recall policy that changes decisions

Status: Proposed

Would narrow the [original independent implementation decision](20261215-implement-the-adaptive-memory-core-independently.md).

## Context

The [caller](../concept.md#when-a-caller-needs-memory) often knows what to
look up. An index or a second search may suffice. The harder case is a
changed circumstance whose consequence the caller has no reason to search
for. A useful association brings that consequence into consideration.
An existing engine can do this too.

## Decision

Keep the local Rust interface and own the smallest policy needed to
change what a later caller remembers. Start with a correctable memory
and a separately editable cue pointing to it. A dream can add a cue
without rewriting the underlying evidence. A later caller can see why
the memory surfaced. Withdrawing the cue preserves subsequent corrections.
Reuse storage and search primitives. Leave graph traversal, numerical
learning and decay open until a cheaper approach fails a decision test.

## Alternatives considered

Consider a proof that changes shows after a dream connected its dispatch
request to a drying instruction. The next caller must be able to find
the new show's instructions without treating the old link as current.

- **Search twice.** Find the assignment, then search for that show.
  Prefer this if callers reliably take the second step within budget.
- **Use an existing engine.** The [inspected Ghost profile](../design/selection.md#freeze-the-reference-before-changing-it)
  can surface neighbors and retain revisions. Its access updates and
  inherited links make a changed assignment and repeated inspection
  important tests. These are risks to check, not measured failures.
- **Wrap it.** Try an ordinary scoped alias and isolated replay first.
  Prefer the adapter if supported operations can withdraw the old cue
  and reproduce the decision cheaply. Verify licensing before reuse.
- **Own the policy.** Prefer a small independent implementation if the
  adapter must duplicate the revision history, filter stale paths and
  reconstruct ranking on every read. Maintaining two competing accounts
  of which link applies would remove much of the saving.

## Consequences

Owning policy costs migrations, recovery tests and long-term maintenance.
The [comparison](../design/evaluation.md#does-association-justify-ownership)
must show where that cost pays off. Useful associations alone do not
justify a custom engine. If the adapter wins, revisit the original decision
before adopting it. No third-party implementation is selected here.

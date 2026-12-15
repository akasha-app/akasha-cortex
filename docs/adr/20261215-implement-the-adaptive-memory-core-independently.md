# Implement the adaptive memory core independently

Status: Accepted

## Context

A retrieval policy can change the very evidence used to evaluate it.
For example, strengthening every pair of results makes replay of yesterday's
queries alter tomorrow's ranking. We need to vary those rules independently,
compare them on the same history and withdraw a regression.

## Decision

Cortex owns the implementation of fragment identity and provenance, graph
semantics, activation, feedback, decay, forgetting and replay. Develop these
from explicit behavioral requirements and independently designed tests.
Existing memory engines serve as references and comparison targets only.

Storage engines, text indexes, vector search and optional local encoders
can be replaceable components. Cortex defines which observations may
change memory and when. A component must leave those decisions observable
and under Cortex control.

## Alternatives considered

- Wrapping an existing engine reduces initial work but couples policy
  experiments to its data model and any side effects of retrieval.
- Forking an engine gives access to its internals but carries its existing
  assumptions, maintenance burden and redistribution obligations.
- Building every storage and search primitive would consume effort without
  improving control over learning policy.

## Consequences

Cortex must maintain its own correctness tests, migration path and evaluation
history. Each policy change needs an identifiable version and a way to
compare it with its predecessor without training on the comparison itself.
No particular algorithm, database or dependency is selected by this decision.

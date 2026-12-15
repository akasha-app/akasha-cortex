# Keep language models optional

Status: Proposed

## Context

A local memory tool receives sensitive information and runs repeatedly in
short-lived processes. Requiring inference would make availability, cost
and reproducibility depend on the model and its host.

## Decision

All essential memory operations work without a language model. Cortex
never calls cloud inference. If semantic interpretation proves necessary,
an optional, replaceable small local model may propose changes. Only
deterministic policy and evidence checks can admit them.

## Alternatives considered

- Requiring a calling agent to interpret every update shifts the dependency
  into the caller and prevents unattended offline maintenance.
- Banning all model assistance makes ambiguous free text harder to handle
  even if a future local experiment demonstrates a clear benefit.

## Consequences

Structured observations and explicit corrections are first-class inputs.
Ambiguity can remain unresolved. Any model experiment must justify its cost
against the same workflow with inference disabled.

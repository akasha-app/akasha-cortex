# Keep language models optional

Status: Proposed

## Context

A local memory tool receives sensitive information and runs repeatedly in
short-lived processes. Requiring inference would make availability, cost
and reproducibility depend on the model and its host.

## Decision

Cortex must run without a model and never depend on cloud inference.
An explicitly configured local encoder may produce vectors for search and
[initial associations](../design/initialization.md). It cannot assert facts,
merge claims or decide which actions to take. A caller may
use a replaceable small local model to interpret permitted evidence and
propose changes. Cortex applies deterministic policy and evidence checks
to proposals regardless of their origin.

## Alternatives considered

- Requiring a calling agent to interpret every update shifts the dependency
  into the caller and prevents unattended offline maintenance.
- Banning all model assistance makes ambiguous free text harder to handle
  even if a future local experiment demonstrates a clear benefit.

## Consequences

Structured observations and explicit corrections are first-class inputs.
Ambiguity can remain unresolved. Any model experiment must justify its cost
against the same workflow with inference disabled.

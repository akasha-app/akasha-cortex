# Akasha Cortex

**Design draft.** No commands or storage formats have shipped.

## What it is

Akasha helps one person delegate decisions as their circumstances change.
Cortex supplies the memory behind those decisions. It is a standalone Rust
CLI that Claude Code and Codex can call directly. It must work offline,
without a running service, a model account or either agent installed.

Imagine a fictional print studio. Its proofs normally go on blue paper.
For the winter show, only exhibition copies switch to white. Months later,
a request for a “gallery sample” should bring back the exception, its limits
and the reason it applies. The next ordinary proof should still be blue.
If an assistant missed the exception, Cortex should learn which cue was
missing without changing what the studio actually requested.

## Who it is for

One person using multiple agents over time. An agent needs a small answer
to “what matters for this decision now?” and a way to check why. The person
needs corrections to stick, private contexts to stay separate and forgotten
material to be distinguishable from material they asked to erase.

## Principles

- Measure success by the decisions that change for the better. A memory
  system can retrieve more relevant passages and still produce worse advice.
- Keep evidence, interpretation and usefulness distinguishable. Learn by
  revising fragments, relationships and retrieval cues without retraining a
  language model. Keep the cheapest method that meets the decision target.
- Treat scope, time and disclosure as constraints. A strong association
  cannot confer authority. A useful memory can still be wrong.
- Keep routine operation deterministic and model-free. Make improvements
  inspectable, bounded and reversible while their evidence is retained.

## First design to evaluate

The [Cortex design](design/recall.md) uses the same local text analysis
for search and discovery. It can find related entries without storing a
link for every pair. Lasting associations require their own evidence.
The [seven-way comparison](design/selection.md) selects Ghost as an
unchanged comparison system. Cortex can depart from it where the
[decision tests](design/evaluation.md) justify the added cost.

## What it does not do

Senses collects observations. Archive keeps human-readable structured
Markdown records, living documents and dated notes. An external service may
own the underlying fact. Cortex owns machine-oriented memory and its
learning history. It accepts selected observations and can point back to a
source. It never polls accounts, edits the source of record, grants permission,
executes a remembered instruction or takes the delegated action.

An external agent conducts the **dream**, an asynchronous review of memory
and its use. It combines permitted observations from Senses with inspection
and replay in Cortex. The agent proposes changes and reviews their effects
in later dreams. Cortex validates memory updates. Changes to agent guidance
or hooks require separate authority. No dedicated coordinator is required.

## Reading guide

- [Why Cortex owns the memory core](adr/20261215-implement-the-adaptive-memory-core-independently.md)
- [Decision on inference](adr/20261215-keep-language-models-optional.md)
- [Proposed caller contract](spec/memory.md)
- [Japanese retrieval and association discovery](design/recall.md)
- [Memory updates and learning alternatives](design/learning.md)
- [Memory units in ACT-R, Soar and LIDA](references/cognitive-architectures.md)
- [Dreams, missed calls and integration changes](design/dreams.md)
- [Storage, deletion and recovery](design/storage.md)
- [Experiments and adoption gates](design/evaluation.md)
- [Prior work and the existing Akasha design](references/prior-work.md)

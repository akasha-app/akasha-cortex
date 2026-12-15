# Akasha Cortex

**Design goals.** The [local prototype](spec/memory.md) implements a subset.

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

## When a caller needs memory

The person delegates a decision. The agent closest to that decision calls
the local CLI where it already works. It can pass the identifiers and
context it has, even when it cannot name the missing consideration.
Another permitted agent can use the same store in a later session.

| Moment                                 | Caller and setting                                                                   | Exchange and purpose                                                                                                              |
| -------------------------------------- | ------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------- |
| Before making a commitment             | An interactive agent drafting a reply                                                | Send the proof ID and proposed pickup time. Retrieve earlier constraints before promising delivery.                               |
| When circumstances change              | An authorized agent reviewing a new observation from Senses during a delegated check | Start from a changed pickup time. Find affected promises and decide whether to alert the person. The runner supplies the trigger. |
| When the person corrects an assumption | The agent receiving the correction in another session                                | Record exactly which instruction changed, its source and when it applies. The next caller can avoid repeating the mistake.        |
| During a quiet moment                  | An external agent during a dream                                                     | Look at one neighborhood, try a useful connection and move on. An outcome can inform a later pass.                                |

For example, the proof ID leads to a show whose samples must dry overnight.
An earlier pickup now puts a promise at risk. The useful outcome is that
the agent checks readiness before confirming. The same association would
be distracting when the person only asks to reformat the reply.

Skip recall when the current request is self-contained. Read the source
of record for the live pickup time. Memory helps identify why that time
matters. It cannot detect the change by itself or authorize a message.

## Principles

- Measure success by the decisions that change for the better. A memory
  system can retrieve more relevant passages and still produce worse advice.
- Keep evidence, interpretation and usefulness distinguishable. Learn by
  revising fragments, relationships and retrieval cues without retraining a
  language model. Keep the cheapest method that meets the decision target.
- Treat scope, time and disclosure as constraints. A strong association
  cannot confer authority. A useful memory can still be wrong.
- Keep routine Cortex operations deterministic and model-free. Make a
  [dream](design/dreams.md) cheap enough to repeat. The next pass can
  work from current memory alone.

## First design to evaluate

[Import again and reuse existing memories](design/initialization.md).
Let a new memory start with a few editable associations from local search.
A short dream can change them or encounter an unrelated memory.
An association can be a guess. Only evidence supports a claim.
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
and its use. It can reorganize existing memories or learn from new
observations supplied by Senses. Cortex validates memory updates. Changes to agent guidance
or hooks require separate authority. No dedicated coordinator is required.

## Reading guide

- [Original ownership decision](adr/20261215-implement-the-adaptive-memory-core-independently.md)
- [Proposal to narrow what Cortex builds](adr/20261215-own-only-the-recall-policy-that-changes-decisions.md)
- [Decision on inference](adr/20261215-keep-language-models-optional.md)
- [Proposed caller contract](spec/memory.md)
- [Repeat imports, initial associations and exploration](design/initialization.md)
- [Japanese retrieval and association discovery](design/recall.md)
- [Focused inspection, semantic retrieval and ranking experiments](design/discovery.md)
- [Memory updates and learning alternatives](design/learning.md)
- [Memory units in ACT-R, Soar and LIDA](references/cognitive-architectures.md)
- [Short dreams and optional integration review](design/dreams.md)
- [Storage, deletion and recovery](design/storage.md)
- [Experiments and adoption gates](design/evaluation.md)
- [Prior work and the existing Akasha design](references/prior-work.md)

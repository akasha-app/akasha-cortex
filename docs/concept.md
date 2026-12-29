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

## Boundaries

Senses collects observations. Archive keeps human-readable records.
Cortex stores machine-oriented fragments and directed links under the
[folder of Cortex](spec/memory.md#where-memories-are-kept). The caller decides
what to admit, checks current evidence, and owns any action. Cortex
does not watch sessions, run an agent or send data to a model service.
[Hooks of an agent](spec/memory.md#remind-an-agent-by-itself) can call it when a
session starts and when the person writes something.

A person can have several secretaries, each with memories of its own. One of
them can be allowed to [read those](spec/memory.md#references) of another. It
can never change them, and nothing it knows goes back.

## What changes with experience

A read never trains the graph. What was asked is
[recorded](spec/memory.md#see-whether-the-memories-help) beside it for the
person to look at. Repeated retrieval is weak evidence of
usefulness. A caller can use a result, contribute to a decision and
still reach the wrong outcome. A correction is stronger evidence than
another retrieval. An external [dream](../skills/akasha-cortex-dream/SKILL.md)
can use that evidence to change fragments, connections or weights in
short passes. It can also leave the graph alone.

An explicit link can surface a constraint that shares no words with the
cue. The [ranking policy](spec/memory.md#start-with-akasha-cortex-recall)
takes one step. This bounds cycles and avoids counting parallel paths
as independent support. Longer chains require another request.
A weight ranks a route. It says nothing about the truth, independence,
importance or validity of its destination. Keep conditions in the text
and verify the source. Similar vectors alone cannot establish identity.

## Storage and limits

Every memory is [a file of its own](adr/20261220-keep-each-memory-in-a-file-of-its-own.md),
so that a service which synchronizes folders can carry them between computers and
another Cortex can read them. The process reads all of them for every command.
Reuse one recall stream to amortize that. Measure the time and memory before
committing to a much larger corpus.

Retirement removes a record from current results. Its text
remains until the person [erases](spec/memory.md#erase-a-memory-for-good)
the record. There is no automatic decay, expiry, rollback or permission
inheritance. Keep stores within one trust
domain. A source filter only narrows a result.

## How to judge a change

Replay the [bilingual fixture](https://github.com/akasha-app/akasha-cortex/blob/main/evaluation/bilingual/README.md) with a
fixed version, resource configuration, order and result budget. Compare
decision hits, displaced useful results, foils, elapsed time and memory.
The [starting graph experiment](https://github.com/akasha-app/akasha-cortex/blob/main/evaluation/README.md#compare-starting-graphs)
isolates the cost of initial links. A change in weight concentration alone
cannot tell whether the returned advice improved a decision. Test that
separately on unseen tasks, including corrections and unrelated controls.

See [prior work](references/prior-work.md), the [engine comparison](design/selection.md)
and the [implementation decision](adr/20261215-implement-the-adaptive-memory-core-independently.md).

# Keep what is read from another record apart

Status: Superseded by
[keep each memory in a file of its own](20261220-keep-each-memory-in-a-file-of-its-own.md).

## Context

A person can have several secretaries, such as one at home and one at work.
The one at work should know what the one at home remembers. What it learns at
work must never travel back, and what it reads must not become its own.
Cortex already takes in a folder of changes that several computers share, but
each of them also offers everything it knows there.

## Decision

Cortex takes in the folder of another record without offering anything there,
and keeps what it read in a separate store for each record. Own memories and
those of other records meet only in an answer.

## Alternatives considered

- Keep all memories in one store and mark where each came from. Every change,
  import and offer would have to leave the marked ones out, and one that
  forgets to would carry private memories away. Two records could also not
  use the same ID.
- Read the folder again for every request and keep nothing. It holds the
  whole past of the record, so every recall would pay for all of it, and the
  vectors of its memories would have to be computed each time.

## Consequences

- A record that is no longer read is gone once its store is deleted.
- No link can lead from one record into another.
- What was read exists twice, so an erasure in the other record takes effect
  here only after Cortex has read it.

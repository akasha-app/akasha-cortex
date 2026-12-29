# Record on this computer what recall answered

Status: Accepted

## Context

Memories are only worth keeping when agents look for them and find what they
need. Nothing told whether they do. The transcripts of the agents say it, but
each agent keeps them in its own form, and Cortex does not read them.

## Decision

Cortex records what it was asked and which memories it answered. The record
stays on the computer it was made on, and never changes a memory or a ranking.

## Alternatives considered

- Count on each memory how often it was found. The counts would travel with the
  memories and make every read a write, and what was asked in vain would leave
  no trace.
- Leave it to the caller. Every agent would have to do it alike, and the one
  that forgets to is the one worth knowing about.

## Consequences

- A query is the person's text. An erasure has to reach the record too, and the
  person can turn it off.
- Computers that share memories each know only their own use.

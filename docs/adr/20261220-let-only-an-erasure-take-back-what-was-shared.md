# Let only an erasure take back what was shared

Status: Accepted. Narrows
[one append-only file per computer](20261219-share-entries-as-one-append-only-file-per-computer.md).

## Context

A password can end up in a memory by mistake. Retiring the memory hides it,
but its text stays in the history and in files that every computer holds.
Those files were only ever appended to, so nothing could remove it.

## Decision

A person can erase an entry. The erasure is final on every computer that
shares the store, whatever was changed elsewhere in the meantime. Each
computer removes the entry from what it keeps and from its own shared file.
Every other change still only appends.

## Alternatives considered

- Let the computer that erases clean every file. Two computers would then
  write one file, and the synchronizing service could keep the wrong one.
- Let the later change win, as for any other change. An edit made apart
  would bring the secret back.
- Encrypt each entry and destroy its key. The key has to reach the other
  computers through the same folder, which keeps copies of it.

## Consequences

- The text stays in the folder until every computer that wrote it has run
  Cortex again.
- The ID of an erased entry stays known and can never be used again.
- An erasure cannot be undone.

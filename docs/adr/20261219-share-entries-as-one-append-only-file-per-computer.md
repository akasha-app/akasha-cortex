# Share entries as one append-only file per computer

Status: Accepted. Narrowed by
[let only an erasure take back what was shared](20261220-let-only-an-erasure-take-back-what-was-shared.md).

## Context

A person works on several computers and expects an agent on each of them to
remember the same things. The graph lives in a database. A service such as
iCloud Drive that copies a database in use can damage it, and it keeps only
one version when two computers changed the file.

## Decision

Every computer keeps a database of its own and appends each changed entry to
a file in a shared folder that no other computer writes. Every computer
combines all of these files. For each memory or link the later change wins.

## Alternatives considered

- Put the database in the synchronized folder. One computer's memories
  replace the other's, and the database can break.
- Share the requests instead of their results. A request names the graph
  version it was based on, which differs between computers, so a request
  accepted on one could be refused on the other.
- Run a server. It would add something to operate, secure and reach for a
  person who already synchronizes files.

## Consequences

- Any service that copies files can carry memories between computers.
- Versions and history stay local to a computer.
- Two changes to one memory are not merged. The earlier one remains in the
  history of the computer that made it and in its file.
- Retired text stays in the shared files.

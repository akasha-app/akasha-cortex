# Keep each memory in a file of its own

Status: Accepted. Supersedes
[one append-only file per computer](20261219-share-entries-as-one-append-only-file-per-computer.md),
[keep what is read from another record apart](20261220-keep-what-is-read-from-another-record-apart.md) and
[let only an erasure take back what was shared](20261220-let-only-an-erasure-take-back-what-was-shared.md).

## Context

A person works on several computers, and a service that synchronizes folders
carries files between them. It can damage a database that is in use, so every
computer kept its own and appended its changes to a shared file. The same
memory then existed in many places. None of them alone said what was true, an
erasure had to reach all of them, and a store that only read another one still
needed a copy of it.

## Decision

A folder with one file for every memory is the only truth. The file holds the
text, the links that lead away from the memory, and what it said before. Every
computer that may change the memories works on this folder, and a store that may
only read them reads it where it lies. Nothing else is kept that cannot be made
from the files.

## Alternatives considered

- One file for all memories. Two computers that change different memories
  before the service has caught up replace each other's work.
- A file for every link too. A memory and its reasons would arrive in parts,
  and nearly every change would touch several files.
- Markdown with front matter. Nobody reads or writes a memory by hand, and a
  text can hold anything that Markdown gives a meaning.
- Keep the database and copy it out for others to read. The copy is always
  old, and only one computer can ever correct a memory.

## Consequences

- The folder can be synchronized, or read by another Cortex, as it is.
- Two computers that change one memory apart leave two files. Both are shown
  until one is merged into the other.
- A batch of changes to several memories can reach another computer in parts.
- What links once were is not kept, only what a memory once said.
- Every command reads all files, which limits how many memories are practical.
- A link can lead to a memory of another record, and can say that it corrects
  it.

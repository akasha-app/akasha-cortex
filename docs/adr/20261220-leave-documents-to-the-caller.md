# Leave documents to the caller

Status: Accepted

## Context

Cortex could split a Markdown document into one memory for each block, link
the blocks, and follow later edits of the document. Blocks of prose make poor
memories: they depend on what stands around them, and a document that changes
replaces them. Documents as a whole are kept and searched by Archive.

## Decision

Cortex takes memories only as the caller words them. It reads no documents.

## Alternatives considered

- Keep it for who wants it. Following a document needs its own history of what
  came from where, which every change of a memory has to respect.

## Consequences

- An agent that learns from a document writes down what matters, and names the
  document as the source.
- Memories that were once made from a document stay as ordinary ones.

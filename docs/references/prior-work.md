# What transfers to Cortex?

The following are design inputs. None establishes that adaptive retrieval
improves decisions for one changing person.

## Existing Akasha

The comparison uses the Go design at revision `26af176`. Its concept,
ADRs and command, directory, collection, memory and record specifications
describe a single text repository. Relevant code paths include
`commands.go`, `internal/check/check.go`, `internal/repo/repo.go` and
`internal/tidy/tidy.go`. This is a behavioral comparison, not a migration
commitment.

| Existing behavior                                                                                                           | Proposed disposition and reason                                                                                                                                                                      |
| --------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Prime loads core and catalog within 16 KiB. Recall reads catalog paths and logs path and time. Tidy counts recalls by file. | Keep a bounded start and on-demand lookup. Charge the catalog to the baseline. A whole file can mix several claims, so its access count measures exposure only.                                      |
| Profile, guidance, source pointers, item IDs, evidence counts, effective dates, conflicts and supersession                  | Preserve the distinctions. Add immutable revisions and origin sets. An imported count alone cannot establish independence. Keep opaque references when a fresh lookup is needed.                     |
| Diary, per-machine usage and agent-led tidy                                                                                 | Preserve misses and corrections as typed events. Separate deterministic maintenance from semantic proposals. File-level popularity cannot identify a helpful cue.                                    |
| Local collection, exclusions, credentials in collectors, narrowing and inbox retries                                        | Leave acquisition and filtering to Senses. Recheck admission in Cortex. Carry idempotency keys across retries, never raw inboxes or credentials.                                                     |
| Schema-checked TOML records, living documents and dated notes                                                               | Leave record management and presentation to Archive or the authoritative service. Preserve the distinction between a snapshot and a current reference.                                               |
| Git pull and push, union of lines, checked commits, history and repository lock                                             | Retain validation, recovery and serialized mutation. Retire Git as the memory protocol. Union can retain conflicting IDs, frequent weight writes create churn and permanent history defeats erasure. |
| Go single binary, no cgo, agent-driven code evolution                                                                       | Keep direct CLI use in Rust. Go build constraints do not transfer. Learning changes data under fixed validation rules and cannot edit its evaluator, code or access policy.                          |

## Independent implementations reviewed

These observations come from static inspection of the linked revisions.
They are comparison questions for an independent design. No benchmark
result or compatibility claim follows from reading the source.

| Reference                                                                                                                                         | Question for Cortex                                                                  | License evidence at that revision                                                                                                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Alaya retrieval](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/alaya/src/retrieval/pipeline.rs#L176-L195) | Can replay avoid changing access strength and associations between results?          | [MIT license text and notice](https://github.com/SecurityRonin/alaya/blob/7e43e0b955dc28a63d5412ff05c7ceb5e8207403/LICENSE)                                                        |
| [MemCore sleep procedure](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/SLEEP.md)                | Which inspection and mutation operations let an external agent review memory safely? | [Manifest](https://github.com/Strawberry-Study-Group/memcli/blob/1d4bd4a19c91c8685a7d382b070b673c5e578d6a/Cargo.toml#L6) and README declare MIT. No standalone license file found. |
| [Ghost context assembly](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/internal/store/context.go#L956-L990)       | How does credit for a direct search hit differ from evidence of a better decision?   | [README](https://github.com/rcliao/ghost/blob/320518a174b44ad316d43c7f9411c83a9dff4f3e/README.md#license) declares MIT. No standalone license file found.                          |
| [Graphiti temporal relations](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/graphiti_core/edges.py#L76-L105)   | How can the system reconstruct a decision made before a late correction?             | [Apache License 2.0](https://github.com/getzep/graphiti/blob/7a8efd5b27a24be9f9e9201568b7d3a09a67a6bf/LICENSE)                                                                     |

### Reference and reuse policy

Describe behavior in original language and cite the source. Write Cortex
code, tests, fixtures, prompts and documentation independently. Do not
copy, translate or port material from the comparison projects. Use invented
scenarios for comparisons. A repository label alone does not establish
the terms for bundled models, datasets or third-party files.

Before adopting a separate component, record its exact release, origin,
applicable terms and required notices. Check transitive dependencies,
model weights and data separately for the intended use and distribution.
Preserve required notices and satisfy any source distribution conditions.
Leave material with unclear or incompatible terms out until resolved.

## What an observer can see

The existing Akasha parsers in `internal/collect/transcripts.go` select
conversation text from Claude Code and Codex. That projection drops tool
calls and results. A dream cannot infer invocation coverage from it alone.

- [Claude Code session storage](https://code.claude.com/docs/en/how-claude-code-works)
  describes local messages, tool use and results. Senses needs only the
  permitted event subset and an explicit account of gaps.
- [Codex hooks](https://learn.chatgpt.com/docs/hooks) document a nullable
  transcript path, an unstable transcript format and post-tool events for
  supported tools. Tool output does not guarantee delivery. A versioned
  adapter must declare what it actually observed.

Neither interface establishes that a result influenced a decision.

## Retrieval and learning

See [What is one memory?](cognitive-architectures.md) for the differences
between ACT-R chunks, Soar rules and LIDA's temporary situations.

- [Gutiérrez et al., HippoRAG (2024)](https://arxiv.org/abs/2405.14831)
  uses LLM extraction, a knowledge graph and query-personalized PageRank
  for multi-hop retrieval. Test the graph separately using supplied links.
  Its QA results do not isolate the benefit of learning edges from outcomes.
- [Haveliwala, Topic-Sensitive PageRank (2002)](https://ilpubs.stanford.edu/573/1/2002-6.pdf)
  biases walks toward topics and combines scores for the query context.
  Compare a query restart distribution with a single neighbor expansion.
  A truncated local walk has no claim to a converged global ranking.
- [Jeh and Widom, Scaling Personalized Web Search (2003)](https://www.ra.ethz.ch/CDstore/www2003/papers/refereed/p185/html/p185-jeh.html)
  relate a preference vector to its personalized PageRank vector and
  decompose computation for reuse. Use a converged small-graph calculation
  as a reference. Cached vectors become suspect when eligibility changes.
- [Park et al., Generative Agents (2023), §4](https://arxiv.org/html/2304.03442v2)
  combines recency, importance and relevance, then builds reflections.
  Simulated believability differs from correct delegation. Test separate
  scores and traceable abstractions, especially when recency rewards reads.
- [Anderson et al., An Integrated Theory of the Mind (2004)](https://www.cs.utexas.edu/~dana/ACT-R.pdf)
  models ACT-R retrieval through base-level and contextual activation,
  including dilution across many associations. Compare time-weighted
  practice and fan penalties with a simple last-event timestamp. Human
  retrieval parameters need independent validation here.
- [Doyle, A Truth Maintenance System (1979)](https://dspace.mit.edu/entities/publication/5377b306-4ecc-4687-b1f5-78cbb4a0543a)
  records justifications so beliefs can be revised when assumptions change.
  Try explicit support dependencies before probabilistic inference. A
  justification graph cannot decide which conflicting source to trust.
- [Lin, Self-Improving Reactive Agents (1992)](https://doi.org/10.1007/BF00992699)
  reuses past experience in reinforcement learning. Replay here compares
  retrieval policies on frozen decision rounds. It creates no new outcomes,
  and logged actions alone cannot reveal the result of an unchosen action.

## Storage evidence

SQLite documents [FTS5 ranking and tokenizers](https://www.sqlite.org/fts5.html),
[WAL concurrency and same-host limits](https://www.sqlite.org/wal.html)
and [residual data in virtual-table shadow tables](https://www.sqlite.org/pragma.html#pragma_secure_delete).
These constrain an experiment. They imply neither adequate multilingual
retrieval nor verified physical deletion.

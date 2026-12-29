# Let the plugin remind the agent

Status: Accepted

## Context

Cortex answers when it is asked. An agent that does not think of asking repeats
a mistake the person already corrected, and a rule for every session is of no
use to a session that never reads it. The agents run commands of a plugin when a
session starts and when the person writes something.

## Decision

The plugin has the agent run Cortex at these moments and hands over what Cortex
answers. A prompt brings memories only when it clearly shares its words with
them. Otherwise the agent sees nothing.

## Alternatives considered

- Only tell the agent in its instructions to recall. It did so in fewer than
  half of the sessions.
- Show the best matches for every prompt. There is always a best match, and an
  agent that is shown unrelated memories learns to pass over all of them.
- Leave the hook to the person. Everyone would have to write the same one, for
  each agent.

## Consequences

- Cortex still watches nothing and runs no agent. It is started for a moment and
  answers from what is there.
- A memory in other words than the prompt is not brought. The agent still has to
  recall on its own.
- What a prompt brings takes room in the conversation, so it is little and is
  not repeated.

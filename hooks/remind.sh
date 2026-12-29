#!/bin/sh
# Hand what an agent tells its hooks to the CLI. Whatever goes wrong is said once,
# when the session starts: a prompt must never wait for it or fail by it.

# An agent started from the desktop has not the PATH of a shell.
if [ -n "${HOMEBREW_PREFIX:-}" ]; then
  brew=$HOMEBREW_PREFIX/bin
else
  brew=/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin
fi
PATH=$PATH:$HOME/.local/bin:$HOME/.nix-profile/bin:$HOME/.cargo/bin:$brew

trouble() {
  if [ "$1" = SessionStart ]; then
    echo "The memories of Akasha Cortex are not available: $2 Tell the person."
  fi
  exit 0
}

command -v akasha-cortex >/dev/null 2>&1 ||
  trouble "$1" "the akasha-cortex command is not installed."
answer=$(akasha-cortex hook 2>/dev/null) ||
  trouble "$1" "akasha-cortex hook failed. The command may be older than its plugin."
[ "$answer" = "{}" ] || printf '%s\n' "$answer"

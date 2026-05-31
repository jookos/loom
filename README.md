# Loom

A reasoning-aware overlay for git. Git records *what* changed; Loom records
*why*: the decision behind the diff, the assumption baked in, the author's
confidence. When future readers (human or AI) wonder why code is shaped the
way it is, `loom why src/foo.py:42` answers.

> **Status:** v0.0.1 — the smallest viable loop. Captures reasoning per hunk,
> queries it back, marks records stale when the underlying code changes. No
> line-drift anchoring yet, no LSP, no guards. See [Limitations](#limitations).

## Install

```bash
git clone <this repo>
cd loom
cargo install --path crates/loom-cli
```

This installs a `loom` binary to `~/.cargo/bin/`.

## Quickstart

```bash
cd my-repo
loom init                                 # creates .loom/ alongside .git/

# make changes, stage them
$EDITOR src/billing.py
git add src/billing.py

# capture reasoning per hunk
loom commit
# ─── src/billing.py (lines 142-178) ───
#   <hunk preview>
# capture reasoning? [y/N]: y
# why this shape?: returns Decimal not float — see #2188
# assumption (blank to skip): caller never mixes currencies
# confidence [high/medium/low/guessing, default medium]: high

# finish the commit
git commit -m "fix proration rounding"

# later, someone asks why
loom why src/billing.py:151
#
# Decision · high confidence · alice · 2026-05-30
#   src/billing.py:142-178
#
#   returns Decimal not float — see #2188
#
#   assumption: caller never mixes currencies
```

## What's in `.loom/`

```
.loom/
├── config.toml              # loom version, settings
└── records/
    └── 01J9X....json        # one file per captured record, ULID-keyed
```

Commit `.loom/` alongside your code. Records merge cleanly because each
record is its own file with a unique ULID name.

## Commands

| Command | What it does |
|---|---|
| `loom init` | Create `.loom/` in the current git repo |
| `loom commit` | Walk staged hunks, prompt for reasoning, stage the records |
| `loom why <file>:<line>` | Show reasoning captured for that location (marks `[stale]` if the file changed since capture) |

## Limitations

v0.0.1 explicitly does *not* do:

- **Line-drift anchoring.** Records pin to exact line numbers and the file's
  blob SHA at capture time. Any edit to the file marks all its records
  `[stale]`. The next version will track lines through edits via blame-based
  re-anchoring.
- **Hunk-importance inference.** Loom prompts on every staged hunk, even
  trivial ones. Type `n` or just press enter to skip.
- **No integration with `git commit`.** `loom commit` only captures and stages
  records — you still run `git commit` yourself afterward. A future version
  will hook into git directly.
- **No LSP / editor integration.** Queries are CLI-only.
- **No guards.** Recorded assumptions don't yet flag diffs that violate them.

## Why this exists

Git preserves the artifact of thinking — the code — and discards almost all
the thinking itself. Every future reader of a codebase pays for that loss:
debugging is mostly the painful reconstruction of intent from variable names
and a one-line commit message. Loom is the smallest layer that captures the
missing context at the moment it's still in someone's head.

## License

MIT

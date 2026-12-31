# Contributing

Open an issue before a large change so the direction is clear.

## Setup

- Rust stable
- Node.js 18+ only if you change the optional TypeScript MCP server

```bash
cargo build
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

The recommended agent interface is the built-in server: `ctx mcp`.

## Branches and commits

- Branch from `main`.
- Keep commits small.
- Use Conventional Commits. `ctx decisions` records `feat`, `fix`, and
  `refactor` subjects.

## Before a pull request

- Add a regression test for every bug fix.
- Keep `--json` output stable, or document the break.
- Do not commit secrets, tokens, or personal machine paths.

## Bug reports

Include what you ran, what you expected, what happened, OS, Rust version,
and `ctx --version`.

# Benchmarks

Measured on 31 December 2026 with `hyperfine` on Linux, 4 cores, release
builds. Repositories were shallow clones. `CTX_AGENT_NO_WATCH=1` was set so
the background watcher did not affect timings.

These numbers are wall-clock means. They are not a promise for every machine.

## Method

```bash
hyperfine --warmup 1 --runs 5 \
  'CTX_AGENT_DATA_DIR=... CTX_AGENT_NO_WATCH=1 ctx -p REPO --json init'
hyperfine --warmup 1 --runs 5 \
  'CTX_AGENT_DATA_DIR=... CTX_AGENT_NO_WATCH=1 ctx -p REPO --json scan'
hyperfine --warmup 2 --runs 10 \
  'CTX_AGENT_DATA_DIR=... CTX_AGENT_NO_WATCH=1 ctx -p REPO --json query TERM'
```

Before = `ctx` 0.1.0 at the start of this work. After = `ctx` 0.2.0.

Indexed file counts after the 0.2.0 scanner: gin 115, flask 116, clap 460,
ctx-agent ~80, trpc 1611, django 3463.

## Init (cold index)

| Repo | Before mean | After mean |
| --- | ---: | ---: |
| gin | 192.8 ms | 125.2 ms |
| flask | 142.6 ms | 91.3 ms |
| clap | 521.7 ms | 250.5 ms |
| ctx-agent | 112.0 ms | 76.2 ms |
| trpc | 1530.1 ms | 557.1 ms |
| django | 4044.2 ms | 2116.8 ms |

## Incremental scan (no file changes)

| Repo | Before mean | After mean |
| --- | ---: | ---: |
| gin | 59.8 ms | 44.8 ms |
| flask | 49.4 ms | 35.9 ms |
| clap | 85.9 ms | 72.1 ms |
| ctx-agent | 41.9 ms | 28.8 ms |
| trpc | 306.8 ms | 165.0 ms |
| django | 785.2 ms | 652.2 ms |

django incremental scan still re-reads every file to compare hashes. That
path is the remaining slow case after an edit-free rescan.

## Query

| Repo / term | Before mean | After mean |
| --- | ---: | ---: |
| gin `Context` | 3.6 ms | 3.3 ms |
| flask `Flask` | 3.8 ms | 3.5 ms |
| clap `Parser` | 2.7 ms | 3.7 ms |
| trpc `initTRPC` | 2.5 ms | 2.6 ms |
| django `QuerySet` | 3.6 ms | 4.8 ms |
| ctx-agent `Database` | 3.3 ms | 3.5 ms |

Query time is still dominated by process startup. Ranking now prefers exact
symbol names; the extra work stays in the same few-millisecond band.

## What changed between the two runs

- Parallel tree-sitter parse
- Language-aware import resolution
- Ranked FTS results with line numbers
- Scanner skips oversized and binary files

Correctness improved more than raw query speed. See
[audit-2026-12.md](audit-2026-12.md).

# Performance and scalability report: feature 010 (scalability and high availability)

Measured by `tests/performance/scalability-ha/main.rs`, run by `tests/performance/scalability-ha/run.sh`
(`SAGAT_PERF_MAX_WAITS` = 1000000). **These are measurements of one machine on one day, not promises** (`NFR-010-PERF`):
each section says what it measured and on what. The machine was shared with other work, which the load
average of each section shows; absolute figures vary from run to run, and the claims that matter are the
structural ones (what grows with what).

The three things the numbers must not be confused with: the **capacity to wait** (how many suspended runs
the database holds, and what each costs), the **active throughput** (step transitions per second), and the
**latency under backlog** (how late a timer fires when many fall due together).

## Step transitions per second (BL02, BL04)

- CPU: Apple M3 Max (16 logical cores), 48 GiB of memory
- OS: Darwin 25.6.0 arm64
- Load average when the scenario began: 16.71 11.19 10.73 (other work on the machine adds noise)
- Build profile of the test process and the services: release
- Commit: 032ca6a48
- PostgreSQL 18.7 (Homebrew) on aarch64-apple-darwin25.6.0
- PostgreSQL configuration: `checkpoint_timeout=900s`, `effective_cache_size=20971528kB`, `fsync=on`, `full_page_writes=on`, `max_connections=400`, `max_wal_size=16384MB`, `random_page_cost=4`, `shared_buffers=2621448kB`, `synchronous_commit=on`, `wal_level=replica`, `work_mem=16384kB`
- Topology: PostgreSQL and the services on one machine (no network between them and the client); each engine replica is a scheduler with its own connection pool; HA of the database is not part of the measurement.

3000 runs of three chained activities per configuration; a worker polls up to 16 tasks and completes each one (a complete is one transition: the commit, the routing and the next step becoming ready). Workers are tasks in this process with sessions of their own, spread over identities (a session budget is 32 per identity). The worker API is served by 1 to 8 replicas, each with a pool of 20 connections (the engine's default is 20): a worker's calls go to the replica its number selects. Closed loop: the workers take work as fast as they can, so the figure is the ceiling of this machine, not a rate that was asked for. PollTasks retries only typed Unavailable, with four total attempts, 200 ms initial exponential delay, random factor [0.5, 1.0] and a 5 s cap; completion and every other application error remain strict. `Final successful poll attempt per task` retains the existing final-attempt elapsed/tasks normalization for successful nonempty polls. `Logical poll` is one successful call from its first attempt through success, including failed attempts and backoff; failed attempts are counters, not separate successful latency samples. Throughput is worker start through the last acknowledged completion and excludes the final empty-poll drain; configuration wall time includes that drain but excludes run/session setup and integrity verification.

| API replicas | Workers | Transitions | Transitions/s | Poll attempts / retryable failures / exhausted calls | Final successful poll attempt per task p50 / p95 / p99 | Successful logical poll p50 / p95 / p99 | Complete p50 / p95 / p99 | Config wall incl. drain | What the active backends of the database were doing (share of 25 ms samples) |
|---:|---:|---:|---:|---:|---|---|---|---:|---|
| 1 | 4 | 9000 | 759 | 575 / 0 / 0 | 2 / 3 / 4 ms | 33 / 49 / 69 ms | 3 / 6 / 9 ms | 11.87 s | CPU:running 50%, Client:ClientRead 32%, IO:DataFileExtend 10%, IO:WalWrite 2% |
| 1 | 16 | 9000 | 991 | 992 / 0 / 0 | 9 / 17 / 31 ms | 76 / 130 / 161 ms | 7 / 12 / 17 ms | 9.10 s | CPU:running 50%, Client:ClientRead 45%, IO:WalWrite 2%, LWLock:WALWrite 1% |
| 1 | 64 | 9000 | 719 | 2304 / 0 / 0 | 76 / 286 / 325 ms | 298 / 395 / 548 ms | 12 / 18 / 26 ms | 12.54 s | CPU:running 56%, Client:ClientRead 40%, IO:WalWrite 2%, LWLock:WALWrite 1% |
| 1 | 128 | 9000 | 682 | 3095 / 0 / 0 | 129 / 416 / 457 ms | 410 / 495 / 589 ms | 14 / 20 / 25 ms | 13.22 s | CPU:running 56%, Client:ClientRead 41%, IO:WalWrite 2%, LWLock:WALWrite 0% |
| 2 | 64 | 9000 | 699 | 2712 / 0 / 0 | 72 / 248 / 306 ms | 240 / 336 / 391 ms | 18 / 28 / 43 ms | 12.90 s | CPU:running 48%, Client:ClientRead 44%, LWLock:WALWrite 4%, LWLock:LockManager 1% |
| 2 | 128 | 9000 | 553 | 3135 / 0 / 0 | 161 / 547 / 647 ms | 510 / 751 / 923 ms | 25 / 44 / 62 ms | 16.28 s | CPU:running 51%, Client:ClientRead 43%, LWLock:WALWrite 2%, IO:WalWrite 2% |
| 4 | 64 | 9000 | 576 | 2890 / 0 / 0 | 71 / 246 / 432 ms | 217 / 437 / 720 ms | 30 / 62 / 104 ms | 15.66 s | CPU:running 50%, Client:ClientRead 44%, LWLock:LockManager 3%, IO:WalWrite 1% |
| 4 | 128 | 9000 | 386 | 4110 / 0 / 0 | 214 / 648 / 876 ms | 546 / 943 / 1184 ms | 47 / 100 / 167 ms | 23.33 s | CPU:running 55%, Client:ClientRead 39%, LWLock:LockManager 2%, LWLock:WALWrite 1% |
| 8 | 128 | 9000 | 301 | 4549 / 0 / 0 | 259 / 781 / 1054 ms | 555 / 1140 / 1573 ms | 79 / 187 / 286 ms | 29.96 s | CPU:running 50%, Client:ClientRead 42%, LWLock:LockManager 4%, LWLock:WALWrite 1% |

The load levels of the specification (FR-010-006), against the best closed-loop figure on this machine:

- 100 transitions/s: **reached** (best measured 991/s)
- 1000 transitions/s: **not reached** (best measured 991/s)
- 5000 transitions/s: **not reached** (best measured 991/s)

`transitions/s` is measured from the start of the workers to the last completion. The workers, the API replicas and the database share the machine.

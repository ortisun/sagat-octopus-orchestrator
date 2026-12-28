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
- Load average when the scenario began: 14.46 12.24 10.41 (other work on the machine adds noise)
- Build profile of the test process and the services: release
- Commit: e8d500190
- PostgreSQL 18.7 (Homebrew) on aarch64-apple-darwin25.6.0
- PostgreSQL configuration: `checkpoint_timeout=900s`, `effective_cache_size=20971528kB`, `fsync=on`, `full_page_writes=on`, `max_connections=400`, `max_wal_size=16384MB`, `random_page_cost=4`, `shared_buffers=2621448kB`, `synchronous_commit=on`, `wal_level=replica`, `work_mem=16384kB`
- Topology: PostgreSQL and the services on one machine (no network between them and the client); each engine replica is a scheduler with its own connection pool; HA of the database is not part of the measurement.

3000 runs of three chained activities per configuration; a worker polls up to 16 tasks and completes each one (a complete is one transition: the commit, the routing and the next step becoming ready). Workers are tasks in this process with sessions of their own, spread over identities (a session budget is 32 per identity). The worker API is served by 1 to 8 replicas, each with a pool of 20 connections (the engine's default is 20): a worker's calls go to the replica its number selects. Closed loop: the workers take work as fast as they can, so the figure is the ceiling of this machine, not a rate that was asked for. PollTasks retries only typed Unavailable, with four total attempts, 200 ms initial exponential delay, random factor [0.5, 1.0] and a 5 s cap; completion and every other application error remain strict. `Final successful poll attempt per task` retains the existing final-attempt elapsed/tasks normalization for successful nonempty polls. `Logical poll` is one successful call from its first attempt through success, including failed attempts and backoff; failed attempts are counters, not separate successful latency samples. Throughput is worker start through the last acknowledged completion and excludes the final empty-poll drain; configuration wall time includes that drain but excludes run/session setup and integrity verification.

| API replicas | Workers | Transitions | Transitions/s | Poll attempts / retryable failures / exhausted calls | Final successful poll attempt per task p50 / p95 / p99 | Successful logical poll p50 / p95 / p99 | Complete p50 / p95 / p99 | Config wall incl. drain | What the active backends of the database were doing (share of 25 ms samples) |
|---:|---:|---:|---:|---:|---|---|---|---:|---|
| 1 | 4 | 9000 | 780 | 576 / 0 / 0 | 2 / 3 / 5 ms | 33 / 51 / 74 ms | 3 / 4 / 6 ms | 11.55 s | CPU:running 65%, Client:ClientRead 31%, IO:WalWrite 3%, LWLock:WALWrite 1% |
| 1 | 16 | 9000 | 953 | 997 / 0 / 0 | 9 / 17 / 31 ms | 79 / 126 / 195 ms | 7 / 11 / 17 ms | 9.45 s | CPU:running 51%, Client:ClientRead 44%, IO:WalWrite 3%, LWLock:WALWrite 1% |
| 1 | 64 | 9000 | 543 | 2255 / 0 / 0 | 100 / 387 / 595 ms | 346 / 707 / 847 ms | 15 / 32 / 51 ms | 16.59 s | CPU:running 58%, Client:ClientRead 38%, IO:WalWrite 2%, LWLock:LockManager 1% |
| 1 | 128 | 9000 | 615 | 2958 / 0 / 0 | 127 / 436 / 796 ms | 398 / 783 / 1011 ms | 14 / 28 / 47 ms | 14.64 s | CPU:running 55%, Client:ClientRead 40%, IO:WalWrite 2%, LWLock:LockManager 1% |
| 2 | 64 | 9000 | 729 | 2656 / 0 / 0 | 67 / 249 / 283 ms | 239 / 328 / 380 ms | 18 / 27 / 43 ms | 12.37 s | CPU:running 50%, Client:ClientRead 46%, LWLock:LockManager 1%, IO:WalWrite 1% |
| 2 | 128 | 9000 | 648 | 3544 / 0 / 0 | 133 / 422 / 466 ms | 404 / 503 / 556 ms | 21 / 27 / 40 ms | 13.91 s | CPU:running 52%, Client:ClientRead 45%, IO:WalWrite 2%, LWLock:LockManager 1% |
| 4 | 64 | 9000 | 630 | 2958 / 0 / 0 | 66 / 216 / 616 ms | 202 / 398 / 660 ms | 28 / 44 / 83 ms | 14.32 s | Client:ClientRead 49%, CPU:running 45%, LWLock:LockManager 3%, IO:WalWrite 1% |
| 4 | 128 | 9000 | 468 | 4294 / 0 / 0 | 178 / 561 / 913 ms | 434 / 688 / 906 ms | 40 / 60 / 105 ms | 19.26 s | CPU:running 42%, Client:ClientRead 36%, LWLock:BufferContent 17%, LWLock:LockManager 1% |
| 8 | 128 | 9000 | 355 | 4895 / 0 / 0 | 212 / 583 / 835 ms | 442 / 849 / 1109 ms | 65 / 125 / 212 ms | 25.37 s | CPU:running 44%, Client:ClientRead 40%, LWLock:BufferContent 6%, LWLock:WALWrite 3% |

The load levels of the specification (FR-010-006), against the best closed-loop figure on this machine:

- 100 transitions/s: **reached** (best measured 953/s)
- 1000 transitions/s: **not reached** (best measured 953/s)
- 5000 transitions/s: **not reached** (best measured 953/s)

`transitions/s` is measured from the start of the workers to the last completion. The workers, the API replicas and the database share the machine.

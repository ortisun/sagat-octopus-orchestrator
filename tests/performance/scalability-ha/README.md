# Run the hot-path dispatch campaign

The campaign finds a bracketed sustained arrival rate, derives its 80 percent load, and measures the three dispatch configurations five times with two poller counts. Each measurement starts a fresh PostgreSQL database through `run.sh`.

The campaign uses one tenant and one external activity per run. It measures database statements, probes, leases, throughput, arrival lateness and backlog. It does not measure scripts or cross-process wake latency.

## Choose the ceiling rates

Create a new directory outside the repository. Give the planner increasing arrival rates in runs per second. Include rates that the host is expected to sustain and one that it is expected to miss.

```bash
python3 scripts/hot-path-campaign.py plan \
  /tmp/sagat-hot-path-campaign \
  --rates 50,75,100,125
```

The command refuses an existing directory. The manifest preserves the rates, output paths and limits of the fixture.

## Measure the ceiling

Run one pending measurement at a time. A limit lets an operator inspect machine load between runs.

```bash
python3 scripts/hot-path-campaign.py run \
  /tmp/sagat-hot-path-campaign \
  --limit 1
```

Repeat the command until it reports that no ceiling run is pending. The runner keeps standard output and standard error under `logs/`. A failed run gets a record under `failures/` and is never replaced. Start a new campaign after investigating a failure.

The ceiling is sustained only when all of these facts hold for the full 180 seconds.

- The arrival generator accepts exactly the requested number of runs in every second.
- Every chain completes inside the arrival window.
- The integrity oracle confirms one completed activity for every run.
- The dispatch counters account for every lease.

The analyzer reports a conservative estimate. The highest passing rate gets an upper bracket only when the next measured rate kept its arrival schedule and the server did not finish its work inside the window. A generator that misses its schedule is inconclusive because it did not offer the requested load. Any generator miss prevents the campaign from proceeding to the matched runs.

## Derive the matched load

Derive 80 percent of the bracketed rate and add the matched runs to the same manifest.

```bash
python3 scripts/hot-path-campaign.py match /tmp/sagat-hot-path-campaign
```

The new runs cover `baseline`, `bound` and `spread`, with two and eight pollers per replica. Each configuration has five repetitions. Run them with the same `run` command.

## Analyze the complete campaign

Write the machine-readable report after every planned run has a sample.

```bash
python3 scripts/hot-path-campaign.py analyze /tmp/sagat-hot-path-campaign
```

The analysis refuses missing runs, failed runs, mixed commits, debug builds, changed fixture dimensions and counters that do not account for all leases. It reports the range and median of throughput, statements per lease and probes per lease.

Success criterion 052-005 requires at most four probes per lease, fewer probes and statements beyond the five-run range, and no throughput fall. A throughput difference inside the observed range is inconclusive and does not pass that check. Passing those checks does not retain a remedy. Success criterion 052-008 still needs either a higher conservative sustained-rate estimate or a ready-to-lease latency improvement beyond the five-run range. The local report marks that decision pending because this fixture measures neither signal at the matched load.

The free standard runner measurements and the ready-to-lease latency campaign remain separate release evidence. A local campaign cannot substitute for them.

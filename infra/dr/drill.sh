#!/usr/bin/env bash
# The disaster-recovery drill of feature 010 (FR-010-007, T010-031): it makes the two disasters a
# single-region deployment has to survive, with real PostgreSQL clusters started here, and measures
# what the plan promises.
#
#   1. Point-in-time recovery. A workload runs while a base backup is taken, a restore point is
#      named, more work is done, and an operator's mistake destroys the schema. A new cluster is
#      restored from the base backup and the archived WAL to the restore point. The journal digest
#      (infra/dr/journal_digest.sql) before and after must be equal, and the journal of every run
#      must replay to its projections. Measured: the time to restore (RTO of this procedure) and what
#      the restore discards (the work after the point).
#   2. Failover to a standby. A primary with a streaming standby is killed with `kill -9` while the
#      platform acknowledges runs as fast as it can. The standby is promoted. Every run the platform
#      acknowledged must be there, if the standby was synchronous. Measured: the time to promote
#      (RTO of the database) and how many acknowledged runs an asynchronous standby loses (RPO).
#
#   infra/dr/drill.sh                      # the report goes to tests/performance/reports/disaster-recovery.md
#   SAGAT_DR_RUNS=20000 infra/dr/drill.sh  # a larger population
# (A step that has not signalled in ten minutes is a drill that has failed, not one that is slow.)
#
# It needs PostgreSQL's server binaries (PGBIN), psql, a Rust toolchain and about 1 GiB of disk. The
# clusters, the archive and the backup are made in a temporary directory and removed at the end
# (SAGAT_DR_KEEP=1 keeps them).
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=infra/dr/verify.sh
source infra/dr/verify.sh
unset SAGAT_DR_ACKED SAGAT_DR_EXPECT_ZERO_LOSS

find_pgbin() {
  local dir
  for dir in "${PGBIN:-}" "$(pg_config --bindir 2>/dev/null || true)" \
             /opt/homebrew/opt/postgresql@*/bin /usr/lib/postgresql/*/bin /usr/local/opt/postgresql@*/bin; do
    if [ -n "$dir" ] && [ -x "$dir/initdb" ] && [ -x "$dir/postgres" ]; then echo "$dir"; return 0; fi
  done
  echo "no PostgreSQL server binaries found: set PGBIN" >&2; return 1
}
PGBIN="$(find_pgbin)"
export PATH="$PGBIN:$PATH"
REPORT="${SAGAT_DR_REPORT:-tests/performance/reports/disaster-recovery.md}"
# The reference objectives the owner set on 2026-10-16 (docs/runbooks/disaster-recovery.md): a
# point-in-time restore within an hour and a failover within five minutes, where the failover is
# the database promotion plus the keeper lease after which another replica takes the shards.
RTO_RESTORE="${SAGAT_DR_RTO_RESTORE_SECONDS:-3600}"
RTO_FAILOVER="${SAGAT_DR_RTO_FAILOVER_SECONDS:-300}"
SHARD_TAKEOVER="${SAGAT_DR_SHARD_TAKEOVER_SECONDS:-15}"
RUNS="${SAGAT_DR_RUNS:-3000}"
BASE_PORT="${SAGAT_DR_BASE_PORT:-55460}"
case "$RUNS$BASE_PORT$RTO_RESTORE$RTO_FAILOVER$SHARD_TAKEOVER" in *[!0-9]*) echo "SAGAT_DR_RUNS, SAGAT_DR_BASE_PORT and the SAGAT_DR_*_SECONDS objectives are numbers" >&2; exit 2;; esac
if ! [[ "$RUNS" =~ ^[1-9][0-9]*$ ]] || [ "$RUNS" -lt 2 ]; then
  echo "SAGAT_DR_RUNS must allow at least one run after the restore point" >&2
  exit 2
fi
WORK="$(mktemp -d "${TMPDIR:-/tmp}/sagat-dr-XXXXXX")"
PIDS=()
cleanup() {
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] || continue; pkill -P "$pid" 2>/dev/null || true; kill "$pid" 2>/dev/null || true; done
  for data in "$WORK"/*/data; do
    [ -f "$data/postmaster.pid" ] && pg_ctl -D "$data" -m immediate stop >/dev/null 2>&1 || true
  done
  if [ "${SAGAT_DR_KEEP:-}" = 1 ]; then echo "kept: $WORK"; else rm -rf "$WORK"; fi
}
trap cleanup EXIT

# The clusters listen on the loopback of a machine others may use, so they ask for a password: a random
# one that exists in this process, in the environment of what it starts, and in a file only this user
# reads (the standby's walreceiver reads the same file).
PASSWORD="$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
(umask 077; printf '%s' "$PASSWORD" > "$WORK/password"; printf '127.0.0.1:*:*:postgres:%s\n' "$PASSWORD" > "$WORK/pgpass")
export PGPASSWORD="$PASSWORD" PGPASSFILE="$WORK/pgpass"

# The first port from $1 up that nothing holds on the loopback. (A fixed port can be taken by whatever else the machine
# runs, or by the source port of a connection that happens to be open: the first run on a CI runner found one.)
free_port() {
  python3 - "$1" <<'PY'
import socket, sys
port = int(sys.argv[1])
while True:
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    try:
        s.bind(("127.0.0.1", port))
        s.close()
        print(port)
        break
    except OSError:
        s.close()
        port += 1
PY
}
now() { perl -MTime::HiRes=time -e 'printf "%.3f\n", time'; }
log() { echo "[$(date +%H:%M:%S)] $*" >&2; }
psqlc() { psql -X -v ON_ERROR_STOP=1 -At -h 127.0.0.1 -U postgres "$@"; }

# A cluster with the settings every case shares. $1 name, $2 port, the rest extra settings.
make_cluster() {
  local name="$1" port="$2"; shift 2
  local data="$WORK/$name/data"
  mkdir -p "$WORK/$name"
  initdb -D "$data" -U postgres --auth=scram-sha-256 --pwfile="$WORK/password" --encoding=UTF8 --locale=C >/dev/null
  {
    echo "port = $port"
    echo "listen_addresses = '127.0.0.1'"
    echo "unix_socket_directories = '$WORK/$name'"
    echo "max_connections = 200"
    echo "shared_buffers = 512MB"
    echo "wal_level = replica"
    echo "max_wal_senders = 5"
    echo "hot_standby = on"
    echo "fsync = on"
    echo "synchronous_commit = on"
    for setting in "$@"; do echo "$setting"; done
  } >> "$data/postgresql.conf"
  echo "$data"
}
start() {
  if ! pg_ctl -D "$1" -l "$1/../log" -w start >/dev/null; then
    echo "a PostgreSQL of the drill did not start; its log:" >&2
    cat "$1/../log" >&2 || true
    return 1
  fi
}

run_test() { # $1 test name; the environment carries the rest
  cargo test --locked -p sagat-tests --test perf_scalability_ha --release -- --test-threads=2 --ignored --nocapture --exact "dr::$1"
}

SUMMARY=""
add() { SUMMARY+="$1"$'\n'; }

# ----------------------------------------------------------------------------- 1. point in time
log "1/2 point-in-time recovery"
P1=$(free_port "$BASE_PORT")
ARCH="$WORK/archive"; mkdir -p "$ARCH"
D1=$(make_cluster primary "$P1" "archive_mode = on" \
  "archive_command = 'test ! -f $ARCH/%f && cp %p $ARCH/%f'" "archive_timeout = 30s" "max_wal_size = 2GB")
start "$D1"
export SAGAT_TEST_DATABASE_URL="postgres://postgres:$PASSWORD@127.0.0.1:$P1/postgres"
export SAGAT_DR_DIR="$WORK/signals"; mkdir -p "$SAGAT_DR_DIR"
export SAGAT_DR_RUNS="$RUNS"
unset SAGAT_DR_PROBE_KEY
probe_key="$(head -c 32 /dev/urandom | base64)"
SAGAT_DR_PROBE_KEY="$probe_key" run_test dr_workload > "$WORK/workload.log" 2>&1 &
PIDS+=($!)
workload=$!
wait_for() {
  local f="$SAGAT_DR_DIR/$1" pid="${2:-$workload}" n=0
  until [ -e "$f" ]; do
    if ! kill -0 "$pid" 2>/dev/null || [ "$n" -ge 3000 ]; then
      echo "Workload exited or timed out before $1" >&2
      return 1
    fi
    sleep 0.2
    n=$((n+1))
  done
}
wait_for a.done
DB=$(cat "$SAGAT_DR_DIR/db")
log "phase A done: database $DB; taking the base backup while phase B runs"
t_backup=$(now)
touch "$SAGAT_DR_DIR/backup.started"
pg_basebackup -h 127.0.0.1 -p "$P1" -U postgres -D "$WORK/base" -Fp -X stream -c fast >/dev/null
t_backup_done=$(now)
wait_for b.done
pg_verifybackup "$WORK/base"
mv "$SAGAT_DR_DIR/objects" "$WORK/objects-backup"
log "phase B done; naming the restore point"
psqlc -p "$P1" -d "$DB" -c "SELECT pg_create_restore_point('drill_target')" >/dev/null
digest_before=$(psqlc -p "$P1" -d "$DB" -f infra/dr/journal_digest.sql)
runs_at_target=$(echo "$digest_before" | sed -n 's/^runs=//p')
events_at_target=$(echo "$digest_before" | sed -n 's/^journal_events=//p')
touch "$SAGAT_DR_DIR/target.set"
wait_for c.done
runs_after=$(psqlc -p "$P1" -d "$DB" -c "SELECT count(*) FROM runs")
if [ "$runs_at_target" != "$((2 * RUNS))" ] || [ "$runs_after" != "$((2 * RUNS + RUNS / 2))" ]; then
  echo "Unexpected population before or after the restore point" >&2
  exit 1
fi
log "phase C done ($((runs_after - runs_at_target)) runs after the point); the operator's mistake"
PGOPTIONS="-c client_min_messages=warning" psqlc -p "$P1" -d "$DB" -c "DROP SCHEMA public CASCADE" >/dev/null
last_wal=$(psqlc -p "$P1" -c "SELECT pg_walfile_name(pg_current_wal_lsn())")
psqlc -p "$P1" -c "SELECT pg_switch_wal()" >/dev/null
for _ in $(seq 1 120); do
  archived=$(psqlc -p "$P1" -c "SELECT coalesce(last_archived_wal, '') FROM pg_stat_archiver")
  [ -n "$archived" ] && [[ ! "$archived" < "$last_wal" ]] && break
  sleep 1
done
[ -n "$archived" ] && [[ ! "$archived" < "$last_wal" ]] || { echo "WAL archive incomplete" >&2; exit 1; }
touch "$SAGAT_DR_DIR/finish"
wait "$workload"
PIDS=()
pg_ctl -D "$D1" -m immediate stop >/dev/null
archived_segments=$(find "$ARCH" -type f ! -name '*.history' ! -name '*.backup' | wc -l | tr -d ' ')

log "restoring to drill_target"
DR="$WORK/restored/data"; mkdir -p "$WORK/restored"
t0=$(now)
cp -R "$WORK/objects-backup" "$SAGAT_DR_DIR/recovered-objects"
cp -R "$WORK/base" "$DR"; chmod 700 "$DR"
rm -f "$DR/pg_wal/"0000* 2>/dev/null || true
P2=$(free_port $((P1 + 1)))
{
  echo "port = $P2"
  echo "listen_addresses = '127.0.0.1'"
  echo "unix_socket_directories = '$WORK/restored'"
  echo "restore_command = 'cp $ARCH/%f \"%p\"'"
  echo "recovery_target_name = 'drill_target'"
  echo "recovery_target_action = 'promote'"
} >> "$DR/postgresql.conf"
touch "$DR/recovery.signal"
t_copied=$(now)
pg_ctl -D "$DR" -l "$WORK/restored/log" -w start >/dev/null
for _ in $(seq 1 600); do
  [ "$(psqlc -p "$P2" -d "$DB" -c 'SELECT pg_is_in_recovery()' 2>/dev/null || echo t)" = f ] && break
  sleep 0.1
done
[ "$(psqlc -p "$P2" -d "$DB" -c 'SELECT pg_is_in_recovery()')" = f ] || exit 1
t_up=$(now)
digest_after=$(psqlc -p "$P2" -d "$DB" -f infra/dr/journal_digest.sql)
t_digest=$(now)
if [ "$digest_before" = "$digest_after" ]; then identical=yes; else identical=NO; fi
log "journal digest identical: $identical"
verify=$(SAGAT_DR_PROBE_KEY="$probe_key" SAGAT_DR_URL="postgres://postgres:$PASSWORD@127.0.0.1:$P2/$DB" run_test dr_verify 2>&1 | verify_report restore "$runs_at_target")
unset probe_key
t_verified=$(now)
pg_ctl -D "$DR" -m fast stop >/dev/null

secs() { perl -e "printf '%.1f', $2 - $1"; }
add "### 1. Point-in-time recovery"
add ""
add "| Step | Result |"
add "|---|---|"
add "| Population | $RUNS runs before the base backup, $RUNS during it, $((RUNS / 2)) after the restore point (a third of the first two phases carried through their activity) |"
add "| Base backup, taken while phase B ran | $(secs "$t_backup" "$t_backup_done") s (\`pg_basebackup -X stream\`) |"
add "| WAL segments archived at the disaster | $archived_segments (16 MiB each; \`archive_timeout = 30s\`) |"
add "| The mistake | \`DROP SCHEMA public CASCADE\` after the restore point, on the primary |"
add "| Restored to | the named restore point \`drill_target\`: $runs_at_target runs, $events_at_target journal events |"
add "| Copy of the base backup | $(secs "$t0" "$t_copied") s |"
add "| WAL replay and promotion, until the database answers | $(secs "$t_copied" "$t_up") s |"
add "| **Time to restore** (copy, replay, promote) | **$(secs "$t0" "$t_up") s** |"
add "| Journal digest before and after | **$identical** (counts and sha256 of the journal and both audit trails) |"
add "| Time to compare digests | $(secs "$t_up" "$t_digest") s |"
add "| Backup manifest, test secret and restored local blob | verified |"
add "| Time to check projections and test data | $(secs "$t_digest" "$t_verified") s |"
add "| Replay of every run against its projections | \`${verify:-not run}\` |"
add "| Discarded by the restore | the $((runs_after - runs_at_target)) runs of phase C: what is written after the point is gone, by definition |"
add ""
add "Digest before the disaster:"
add ""
add '```'
add "$digest_before"
add '```'
add ""
add "Digest of the restored database:"
add ""
add '```'
add "$digest_after"
add '```'
[ "$identical" = yes ] || { echo "THE RESTORED JOURNAL DIFFERS" >&2; echo "$SUMMARY"; exit 1; }
restore_seconds=$(secs "$t0" "$t_up")
perl -e "exit($restore_seconds <= $RTO_RESTORE ? 0 : 1)" || { echo "THE RESTORE TOOK ${restore_seconds} s, OVER THE ${RTO_RESTORE} s OBJECTIVE" >&2; echo "$SUMMARY"; exit 1; }

# ----------------------------------------------------------------------------- 2. failover
failover() { # $1 label, $2 synchronous_standby_names ('' = asynchronous), $3 port offset
  local label="$1" names="$2" off="$3"
  # Each mode runs in its own subshell with its own workload.
  local pp sp
  pp=$(free_port $((BASE_PORT + off))) || exit 1
  sp=$(free_port $((pp + 1))) || exit 1
  local sync_conf=""
  [ -n "$names" ] && sync_conf="synchronous_standby_names = '$names'"
  local dp; dp=$(make_cluster "primary-$label" "$pp" "${sync_conf:-synchronous_standby_names = ''}")
  start "$dp" || exit 1
  local ds="$WORK/standby-$label/data"; mkdir -p "$WORK/standby-$label"
  PGAPPNAME=standby1 pg_basebackup -h 127.0.0.1 -p "$pp" -U postgres -D "$ds" -R -X stream -c fast >/dev/null || exit 1
  {
    echo "port = $sp"
    echo "unix_socket_directories = '$WORK/standby-$label'"
  } >> "$ds/postgresql.conf"
  chmod 700 "$ds"
  start "$ds" || exit 1
  for _ in $(seq 1 100); do
    [ -n "$(psqlc -p "$pp" -c "SELECT 1 FROM pg_stat_replication WHERE state = 'streaming'")" ] && break
    sleep 0.2
  done
  local mode
  mode=$(psqlc -p "$pp" -c "SELECT sync_state FROM pg_stat_replication WHERE state = 'streaming'") || exit 1
  log "2/2 failover, standby $label (the primary reports it as: $mode)"

  export SAGAT_TEST_DATABASE_URL="postgres://postgres:$PASSWORD@127.0.0.1:$pp/postgres"
  export SAGAT_DR_DIR="$WORK/signals-$label"; mkdir -p "$SAGAT_DR_DIR"
  run_test dr_acked_workload > "$WORK/acked-$label.log" 2>&1 &
  local load=$!
  trap 'if [ -n "$load" ]; then pkill -P "$load" 2>/dev/null || true; kill "$load" 2>/dev/null || true; fi' EXIT
  wait_for workload.ready "$load" || exit 1
  # The timed load starts after the first durable start. Check the mode again at the fault.
  sleep 8
  mode=$(psqlc -p "$pp" -c "SELECT sync_state FROM pg_stat_replication WHERE state = 'streaming'") || exit 1
  case "$label/$mode" in
    synchronous/sync|asynchronous/async) ;;
    *) echo "Standby is not streaming in the requested mode" >&2; exit 1 ;;
  esac
  [ ! -f "$SAGAT_DR_DIR/workload.done" ] && kill -0 "$load" 2>/dev/null || exit 1
  local pm
  pm=$(head -1 "$dp/postmaster.pid") || exit 1
  [[ "$pm" =~ ^[1-9][0-9]+$ ]] || exit 1
  local children; children=$(pgrep -P "$pm" || true)
  local t_kill; t_kill=$(now)
  kill -9 "$pm" || exit 1
  # shellcheck disable=SC2086
  if [ -n "$children" ]; then kill -9 $children 2>/dev/null || true; fi
  pg_ctl -D "$ds" -w promote >/dev/null || exit 1
  for _ in $(seq 1 600); do
    [ "$(psqlc -p "$sp" -c 'SELECT pg_is_in_recovery()' 2>/dev/null || echo t)" = f ] && break
    sleep 0.05
  done
  [ "$(psqlc -p "$sp" -c 'SELECT pg_is_in_recovery()')" = f ] || exit 1
  local t_promoted; t_promoted=$(now)
  touch "$SAGAT_DR_DIR/stop" || exit 1
  wait "$load" || exit 1
  trap - EXIT
  [ -f "$SAGAT_DR_DIR/workload.done" ] || exit 1
  local db; db=$(cat "$SAGAT_DR_DIR/db")
  local out
  out=$(SAGAT_DR_URL="postgres://postgres:$PASSWORD@127.0.0.1:$sp/$db" SAGAT_DR_ACKED="$SAGAT_DR_DIR/acked" \
        run_test dr_verify 2>&1 | verify_report "$label") || exit 1
  pg_ctl -D "$ds" -m fast stop >/dev/null || exit 1
  # (This runs in a subshell, so the row goes to a file the main script reads.)
  echo "| $label | $mode | $(secs "$t_kill" "$t_promoted") s | ${out:-not run} |" >> "$WORK/failover-rows"
  secs "$t_kill" "$t_promoted" > "$WORK/promote-$label"
}
add ""
add "### 2. Failover to a standby (\`kill -9\` of the primary while the platform acknowledges runs)"
add ""
add "| Standby | State reported by the primary | Time to promote (RTO of the database) | After the failover |"
add "|---|---|---:|---|"
(failover synchronous "FIRST 1 (standby1)" 10)
(failover asynchronous "" 20)
SUMMARY+="$(cat "$WORK/failover-rows")"$'\n'
add ""
add "What these rows say, and what they do not:"
add ""
add "- The synchronous standby loses nothing, as it must: the primary does not acknowledge a commit before the standby has it, so what the platform acknowledged is there (RPO zero for acknowledged work). The drill fails if that ever stops being true."
add "- The asynchronous row reports how many acknowledgements were missing in this run. Loss depends on replication lag at the fault. A loopback result does not predict the lag on your network."
add "- The time to promote is the database's (the kill until the promoted standby answers). The platform's own recovery after it is the keeper's: another replica takes the dead replica's shards when its lease ends (15 s by default) and the passes are idempotent (docs/runbooks/scaling.md); the engine reconnects by itself."
add ""
promote_seconds=$(cat "$WORK/promote-synchronous")
perl -e "exit($promote_seconds + $SHARD_TAKEOVER <= $RTO_FAILOVER ? 0 : 1)" || { echo "THE FAILOVER TOOK ${promote_seconds} s + ${SHARD_TAKEOVER} s OF SHARD TAKEOVER, OVER THE ${RTO_FAILOVER} s OBJECTIVE" >&2; exit 1; }
SUMMARY+=$'\n'"Objectives (owner, 2026-10-16): restore ${restore_seconds} s against ${RTO_RESTORE} s; failover ${promote_seconds} s of promotion + ${SHARD_TAKEOVER} s of shard takeover against ${RTO_FAILOVER} s; RPO 0 on the synchronous standby: met."$'\n'

{
  echo "# Disaster recovery drill (feature 010)"
  echo
  echo "Run by \`infra/dr/drill.sh\` on $(date -u +%Y-%m-%d) with $("$PGBIN/postgres" --version), commit $(git rev-parse --short HEAD), on $(uname -srm)."
  echo "The clusters, the archive and the standbys ran on one machine; the numbers are of this procedure on this"
  echo "machine, not an objective for your deployment (see docs/runbooks/disaster-recovery.md for how to run it"
  echo "against yours). A real restore adds the time to fetch the backup from where it is kept."
  echo
  echo "$SUMMARY"
} > "$REPORT"
log "report: $REPORT"

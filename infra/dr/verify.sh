# shellcheck shell=bash
# Read the verifier to EOF so pipefail also catches a failure after the counts.
# Print only validated fields. Process output can include connection details.
verify_report() {
  local mode="$1" expected="${2:-0}"
  awk -v mode="$mode" -v expected="$expected" '
    /^verified=/ {
      if (++reports != 1 || $0 !~ /^verified=[0-9]+ failed=0$/) invalid=1
      replay=$0
      verified=substr($1,10)+0
    }
    /^external_probe=/ {
      if (mode != "restore" || ++probes != 1 || $0 != "external_probe=ok") invalid=1
    }
    /^acknowledged=/ {
      if (++counts != 1 || $0 !~ /^acknowledged=[1-9][0-9]* present=[0-9]+ lost=[0-9]+$/) invalid=1
      result=$0
      ack=substr($1,14)+0
      present=substr($2,9)+0
      lost=substr($3,6)+0
    }
    END {
      if (invalid || reports != 1) exit 1
      if (mode == "restore") {
        if (probes != 1 || counts || verified == 0 || verified != expected) exit 1
        print replay
      } else {
        if (mode != "synchronous" && mode != "asynchronous") exit 1
        if (counts != 1 || ack != present + lost || present > verified) exit 1
        if (mode == "synchronous" && lost != 0) exit 1
        print replay, result
      }
    }
  ' || { echo "Invalid or incomplete recovery evidence for $mode" >&2; return 1; }
}

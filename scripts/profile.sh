#!/usr/bin/env bash
# Profiles one metorex run with the operating system's sampling profiler and
# writes the report to a file. The binary is the `profiling` build, a release
# build with line tables, so the report names the file and line of each
# frame.
#
#   scripts/profile.sh REPORT [metorex arguments...]
#
# On macOS the profiler is `sample`, which comes with the system, and the
# report is its call tree followed by the functions most often on top of the
# stack. On Linux it is `perf`, and the report is `perf report --stdio`, with
# the recording beside it as REPORT.data.
#
# With PROFILE_FROM set, sampling starts once the program prints a line
# holding that text, so the time spent loading before it is left out. For a
# ruby-bench benchmark that line is the harness's header, `itr:   time`.

set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: scripts/profile.sh REPORT [metorex arguments...]" >&2
  exit 2
fi

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
REPORT="$1"
shift

cargo build --profile profiling --manifest-path "$REPO_ROOT/Cargo.toml" >&2
METOREX="$TARGET_DIR/profiling/metorex"

# Starts the program, and with PROFILE_FROM, waits until it has printed that
# text or exited. What it prints still reaches standard output.
start_program() {
  if [ -z "${PROFILE_FROM:-}" ]; then
    "$METOREX" "$@" &
    program=$!
    return
  fi
  printed="$(mktemp)"
  trap 'rm -f "$printed"' EXIT
  "$METOREX" "$@" > >(tee "$printed") &
  program=$!
  until grep -qF -- "$PROFILE_FROM" "$printed" || ! kill -0 "$program" 2> /dev/null; do
    sleep 0.05
  done
}

case "$(uname)" in
  Darwin)
    start_program "$@"
    # `sample` stops when the program exits, so the hour is an upper bound
    # rather than how long it samples.
    sample "$program" 3600 -mayDie -file "$REPORT" > /dev/null 2>&1 &
    profiler=$!
    status=0
    wait "$program" || status=$?
    wait "$profiler" || true
    ;;
  *)
    status=0
    if [ -z "${PROFILE_FROM:-}" ]; then
      perf record --call-graph dwarf -o "$REPORT.data" -- "$METOREX" "$@" || status=$?
    else
      start_program "$@"
      # perf stops recording when the program it attached to exits.
      perf record --call-graph dwarf -o "$REPORT.data" -p "$program" || true
      wait "$program" || status=$?
    fi
    perf report -i "$REPORT.data" --stdio --no-children > "$REPORT"
    ;;
esac
echo "wrote $REPORT" >&2
exit "$status"

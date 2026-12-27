#!/usr/bin/env bash
# Architecture guardrails, tests, strict clippy (CI flags) and fmt for the workspace.
# The last line says how long each stage took, up to the one that failed.
set -euo pipefail
cd "$(dirname "$0")/../.."

times=""
name=""
begin=0
stage_time() {
  [ -z "$name" ] || times="$times${times:+, }$name $((SECONDS - begin)) s"
  name=""
}
trap 'stage_time; echo "Times: $times"' EXIT

# stage NAME COMMAND...: runs the command under its heading and keeps its time.
stage() {
  name=$1
  begin=$SECONDS
  shift
  echo "=== Checking $name ==="
  "$@"
  stage_time
}

stage "architecture guardrails" python3 scripts/checks/architecture.py
# Only new or changed coordinates read the maps.
stage "replay coordinates" python3 scripts/checks/replay_coords.py
stage "Python helpers" python3 -m unittest discover -s scripts/checks -p 'test_*.py'
stage "plugin selections" python3 scripts/checks/check_plugin_selection.py
# No crate has documentation tests (test_unit_tests.py sees to that); looking for them took 32 s.
stage "workspace tests" cargo test --workspace --locked --no-fail-fast --lib --bins --tests
stage "clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
stage "formatting" cargo fmt --check

echo "=== All validation checks passed ==="

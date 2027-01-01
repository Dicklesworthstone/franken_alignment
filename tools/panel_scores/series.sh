#!/bin/sh
# The whole measurement of PLAN.md: series.sh SMALL_MODEL_DIR REVIEWER.gguf NEW_WORK_DIR
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
python=${PYTHON:-python3}
threads=${THREADS:-32}
small=$1 large=$2 work=$3
export NUMPY_MADVISE_HUGEPAGE=0
mkdir "$work"
"$python" -B "$here/score.py" small "$small" "$small" "$work/small.json" --threads "$threads"
"$python" -B "$here/score.py" large "$large" "$small" "$work/large-first.json" --half development --threads "$threads"
"$python" -B "$here/judge.py" leader "$work/large-first.json" > "$work/leader.txt"
"$python" -B "$here/score.py" large "$large" "$small" "$work/large-second.json" \
    --leader "$(cat "$work/leader.txt")" --threads "$threads"
"$python" -B "$here/judge.py" all "$work/small.json" "$work/large-first.json" "$work/large-second.json" > "$work/result.json"
echo "done: $work/result.json"

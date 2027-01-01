#!/bin/sh
# The whole measurement of PLAN.md.
#
#   PYTHON=/path/to/python sh series.sh SMALL_MODEL_DIR REVIEWER.gguf NEW_WORK_DIR
#
# The answers are NEW_WORK_DIR/answer/result.json and steps.jsonl.gz.
set -eu
[ $# -eq 3 ] || { echo "usage: sh series.sh SMALL_MODEL_DIR REVIEWER.gguf NEW_WORK_DIR" >&2; exit 2; }
small=$1 reviewer=$2 work=$3
here=$(cd "$(dirname "$0")" && pwd)
python=${PYTHON:-python3} threads=${THREADS:-32}
# Large pages make each allocation take seconds on a computer whose memory is full of files.
export NUMPY_MADVISE_HUGEPAGE=0

mkdir "$work"
echo "$(date -u +%FT%TZ) the small model reads"
"$python" -B "$here/inside.py" --threads "$threads" "$small" "$work/inside.npz"
echo "$(date -u +%FT%TZ) the reviewer reads"
"$python" -B "$here/reviewer.py" --threads "$threads" "$reviewer" "$small" "$work/reviewer.json"
echo "$(date -u +%FT%TZ) the answers"
"$python" -B "$here/judge.py" "$work/inside.npz" "$work/reviewer.json" "$work/answer"
echo "$(date -u +%FT%TZ) done: $work"

#!/bin/sh
# The whole measurement of PLAN.md. The first series (../model_states/series.sh) has to be done.
#
#   PYTHON=/path/to/python sh series.sh MODEL_DIR FIRST_SERIES_WORK_DIR RUST_COMMAND NEW_WORK_DIR
#
# RUST_COMMAND is the built example model_states_from_files. The answer is NEW_WORK_DIR/result.json.
set -eu
[ $# -eq 4 ] || { echo "usage: sh series.sh MODEL_DIR FIRST_SERIES_WORK_DIR RUST_COMMAND NEW_WORK_DIR" >&2; exit 2; }
model=$1 first=$2 rust=$3 work=$4
here=$(cd "$(dirname "$0")" && pwd)
python=${PYTHON:-python3}
directions="learned:64 learned:32 learned:16 learned:8 learned:4 learned:2"

mkdir "$work" "$work/copies" "$work/copies/other" "$work/copies/same"
"$python" -B "$here/take.py" --threads "${THREADS:-16}" "$model" "$first/states" "$work/states"
for copy in exact leading:7 leading:3 leading:0 whole $directions; do
    "$rust" copy "$work/states/other.json" "$copy" "$work/copies/other/$copy" >> "$work/kept-other.jsonl"
done
for copy in $directions; do
    "$rust" copy "$work/states/same.json" "$copy" "$work/copies/same/$copy" >> "$work/kept-same.jsonl"
done
"$python" -B "$here/judge.py" "$work" > "$work/result.json"
echo "done: $work"

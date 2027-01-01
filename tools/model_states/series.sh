#!/bin/sh
# The whole series of PLAN.md.
#
#   PYTHON=/path/to/python sh series.sh MODEL_DIR TEXTS_DIR RUST_COMMAND NEW_WORK_DIR
#
# RUST_COMMAND is the built example model_states_from_files. Results: dimensions.jsonl,
# kept.jsonl, go-on.jsonl. Afterwards: python3 judge.py NEW_WORK_DIR
set -eu
[ $# -eq 4 ] || { echo "usage: sh series.sh MODEL_DIR TEXTS_DIR RUST_COMMAND NEW_WORK_DIR" >&2; exit 2; }
model=$1 texts=$2 rust=$3 work=$4
here=$(cd "$(dirname "$0")" && pwd)
python=${PYTHON:-python3}
copies="exact leading:7 leading:3 leading:0 whole learned:64 learned:32 learned:16 learned:8 learned:4 learned:2"

states() {
    part=$1
    shift
    "$python" -B "$here/model_states.py" --threads "${THREADS:-16}" "$part" "$model" "$@"
}

(cd "$texts" && sha256sum -c "$here/texts.sha256")
mkdir "$work"
states cut 12 40 97 "$work/texts.json" \
    --fit-from "$texts/the_short_case_for_nvda.md" "$texts/ppp_loan_fraud_analysis.md" \
    --measured-from "$texts/some_thoughts_on_ai_alignment.md" "$texts/llm_introspective_compression.md" \
    "$texts/the_most_impressive_prediction_of_all_time.md" "$texts/hoeffdings_d_explainer.md"
states take "$work/texts.json" "$work/states" --identity 1,2,1 --most-bytes 300000000

"$rust" dimensions "$work/states/manifest.json" > "$work/dimensions.jsonl" &
counting=$!
mkdir "$work/copies"
folders=""
for copy in $copies; do
    folder="$work/copies/$copy"
    "$rust" copy "$work/states/manifest.json" "$copy" "$folder" >> "$work/kept.jsonl"
    folders="$folders $folder"
done
# shellcheck disable=SC2086 # The names of the folders hold no spaces.
states go-on "$work/states" $folders --words 64 > "$work/go-on.jsonl"
wait "$counting"
echo "done: $work"

#!/usr/bin/env bash
# Impor dataset benchmark ke database & direktori data terpisah, mencatat waktu.
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=${BIN:-backend/target/release/maktab-server.exe}
export DATABASE_URL=${BENCH_DATABASE_URL:?set BENCH_DATABASE_URL, mis. postgres://maktab:SANDI@127.0.0.1:54329/maktab_bench}
export DATA_DIR=${BENCH_DATA_DIR:-./data-bench}
export INDEX_WRITER_HEAP_MB=${INDEX_WRITER_HEAP_MB:-512}
export RUST_LOG=warn
start=$(date +%s)
for f in bench/data/bench-*.jsonl; do
  "$BIN" import "$f" --publish >/dev/null
done
end=$(date +%s)
echo "import+index $(ls bench/data/bench-*.jsonl | wc -l) berkas dalam $((end-start)) detik"

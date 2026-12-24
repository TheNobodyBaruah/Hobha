#!/usr/bin/env bash
# Spike S1 in CI: build Postgres with pgvector, then run the crash test twice.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --locked
python3 prepare.py "$1/pg" | tee "$1/prepare.log"
pg=$(tail -n 1 "$1/prepare.log" | tr -d '\r')
for i in 1 2; do
  cargo run --quiet --locked -- run "$pg" "$1/run$i"
done

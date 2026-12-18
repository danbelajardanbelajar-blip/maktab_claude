#!/usr/bin/env bash
# Restore MAKTAB dari direktori backup. MENIMPA database tujuan.
#   MODE=docker scripts/restore.sh backups/maktab-YYYYmmdd-HHMMSS
#   DATABASE_URL=... DATA_DIR=... PG_BIN=... scripts/restore.sh <dir>
#
# Bila backup memuat shamela-index.tar, indeks koleksi Syamilah dipulihkan apa
# adanya. Bila tidak, indeks dibangun ulang otomatis saat server mulai.
# Berkas sumber maktabah.db tidak disentuh.
set -euo pipefail
cd "$(dirname "$0")/.."
SRC=${1:?pemakaian: restore.sh <direktori-backup>}
MODE=${MODE:-local}
( cd "$SRC" && sha256sum -c SHA256SUMS )
if [ "${CONFIRM:-}" != "yes" ]; then
  read -r -p "Ini akan MENIMPA database dan berkas. Ketik 'yes' untuk lanjut: " ans
  [ "$ans" = "yes" ] || { echo "Dibatalkan"; exit 1; }
fi
HAS_INDEX=0
[ -f "$SRC/shamela-index.tar" ] && HAS_INDEX=1

if [ "$MODE" = "docker" ]; then
  . scripts/lib-compose.sh
  COMPOSE=$(compose_cmd)
  $COMPOSE stop backend frontend
  $COMPOSE exec -T postgres pg_restore -U maktab -d maktab --clean --if-exists --no-owner < "$SRC/db.dump"
  $COMPOSE run --rm --no-deps -T --entrypoint sh backend -c 'rm -rf /data/files /data/index && tar -C /data -xf -' < "$SRC/files.tar"
  if [ "$HAS_INDEX" = "1" ]; then
    $COMPOSE run --rm --no-deps -T --entrypoint sh backend -c 'rm -rf /data/shamela && tar -C /data -xf -' < "$SRC/shamela-index.tar"
  fi
  $COMPOSE up -d backend frontend
else
  : "${DATABASE_URL:?set DATABASE_URL}"
  PG_BIN=${PG_BIN:-}
  "${PG_BIN:+$PG_BIN/}pg_restore" --clean --if-exists --no-owner -d "$DATABASE_URL" "$SRC/db.dump"
  DATA_DIR=${DATA_DIR:-./data}
  mkdir -p "$DATA_DIR"
  rm -rf "$DATA_DIR/files" "$DATA_DIR/index"
  tar -C "$DATA_DIR" -xf "$SRC/files.tar"
  if [ "$HAS_INDEX" = "1" ]; then
    rm -rf "$DATA_DIR/shamela"
    tar -C "$DATA_DIR" -xf "$SRC/shamela-index.tar"
  fi
fi
if [ "$HAS_INDEX" = "1" ]; then
  echo "Restore selesai (termasuk indeks Syamilah). Mulai ulang server."
else
  echo "Restore selesai. Mulai ulang server; indeks akan dibangun ulang otomatis."
fi

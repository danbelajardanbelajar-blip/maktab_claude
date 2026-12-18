#!/usr/bin/env bash
# Restore MAKTAB dari direktori backup. MENIMPA database tujuan.
#   MODE=docker scripts/restore.sh backups/maktab-YYYYmmdd-HHMMSS
#   DATABASE_URL=... DATA_DIR=... PG_BIN=... scripts/restore.sh <dir>
# Setelah restore, indeks dibangun ulang otomatis saat server mulai.
set -euo pipefail
cd "$(dirname "$0")/.."
SRC=${1:?pemakaian: restore.sh <direktori-backup>}
MODE=${MODE:-local}
( cd "$SRC" && sha256sum -c SHA256SUMS )
if [ "${CONFIRM:-}" != "yes" ]; then
  read -r -p "Ini akan MENIMPA database dan berkas. Ketik 'yes' untuk lanjut: " ans
  [ "$ans" = "yes" ] || { echo "Dibatalkan"; exit 1; }
fi
if [ "$MODE" = "docker" ]; then
  COMPOSE="docker compose -f deploy/docker-compose.yml --env-file deploy/.env"
  $COMPOSE stop backend frontend
  $COMPOSE exec -T postgres pg_restore -U maktab -d maktab --clean --if-exists --no-owner < "$SRC/db.dump"
  $COMPOSE run --rm --no-deps -T --entrypoint sh backend -c 'rm -rf /data/files /data/index && tar -C /data -xf -' < "$SRC/files.tar"
  $COMPOSE up -d backend frontend
else
  : "${DATABASE_URL:?set DATABASE_URL}"
  PG_BIN=${PG_BIN:-}
  "${PG_BIN:+$PG_BIN/}pg_restore" --clean --if-exists --no-owner -d "$DATABASE_URL" "$SRC/db.dump"
  DATA_DIR=${DATA_DIR:-./data}
  mkdir -p "$DATA_DIR"
  rm -rf "$DATA_DIR/files" "$DATA_DIR/index"
  tar -C "$DATA_DIR" -xf "$SRC/files.tar"
fi
echo "Restore selesai. Jalankan/mulai ulang server; indeks akan dibangun ulang otomatis."

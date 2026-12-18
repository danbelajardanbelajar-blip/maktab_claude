#!/usr/bin/env bash
# Backup MAKTAB: database (pg_dump format custom) + berkas unggahan.
# Indeks pencarian TIDAK perlu di-backup: dibangun ulang dari database.
#
# Mode Docker (produksi):  MODE=docker scripts/backup.sh
# Mode lokal:              DATABASE_URL=... DATA_DIR=./data PG_BIN=.devtools/pgsql/bin scripts/backup.sh
# Retensi: KEEP=14 (jumlah backup terakhir yang disimpan)
set -euo pipefail
cd "$(dirname "$0")/.."
MODE=${MODE:-local}
OUT=${BACKUP_DIR:-./backups}
KEEP=${KEEP:-14}
STAMP=$(date +%Y%m%d-%H%M%S)
DEST="$OUT/maktab-$STAMP"
mkdir -p "$DEST"

if [ "$MODE" = "docker" ]; then
  COMPOSE="docker compose -f deploy/docker-compose.yml --env-file deploy/.env"
  $COMPOSE exec -T postgres pg_dump -U maktab -d maktab -Fc --no-owner > "$DEST/db.dump"
  $COMPOSE exec -T backend tar -C /data -cf - files > "$DEST/files.tar"
else
  : "${DATABASE_URL:?set DATABASE_URL}"
  PG_BIN=${PG_BIN:-}
  "${PG_BIN:+$PG_BIN/}pg_dump" -Fc --no-owner -d "$DATABASE_URL" -f "$DEST/db.dump"
  DATA_DIR=${DATA_DIR:-./data}
  if [ -d "$DATA_DIR/files" ]; then tar -C "$DATA_DIR" -cf "$DEST/files.tar" files; else tar -cf "$DEST/files.tar" -T /dev/null; fi
fi

( cd "$DEST" && sha256sum db.dump files.tar > SHA256SUMS )
echo "{\"created\":\"$STAMP\",\"mode\":\"$MODE\"}" > "$DEST/manifest.json"
echo "Backup selesai: $DEST ($(du -sh "$DEST" | cut -f1))"

# Retensi
ls -1dt "$OUT"/maktab-* 2>/dev/null | tail -n +$((KEEP + 1)) | xargs -r rm -rf

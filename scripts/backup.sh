#!/usr/bin/env bash
# Backup MAKTAB: database PostgreSQL (pg_dump format custom) + berkas unggahan.
#
# Opsi:
#   INCLUDE_INDEX=1  ikut simpan indeks koleksi Syamilah (DATA_DIR/shamela, ±9 GB).
#                    Tanpa ini, indeks dibangun ulang otomatis setelah restore
#                    (±1,5 jam pada 4 inti). Indeks mode PostgreSQL tidak pernah
#                    di-backup (dibangun ulang dari database dalam hitungan menit).
#   KEEP=14          jumlah backup terakhir yang disimpan.
#
# Berkas sumber maktabah.db TIDAK di-backup oleh skrip ini (53 GB, baca-saja,
# tidak pernah diubah MAKTAB). Simpan salinan aslinya terpisah; manifest mencatat
# ukuran & waktu modifikasinya untuk verifikasi.
#
# Mode Docker (produksi):  MODE=docker scripts/backup.sh
# Mode lokal:              DATABASE_URL=... DATA_DIR=./data PG_BIN=.devtools/pgsql/bin [SHAMELA_DB=...] scripts/backup.sh
set -euo pipefail
cd "$(dirname "$0")/.."
MODE=${MODE:-local}
OUT=${BACKUP_DIR:-./backups}
KEEP=${KEEP:-14}
INCLUDE_INDEX=${INCLUDE_INDEX:-0}
STAMP=$(date +%Y%m%d-%H%M%S)
DEST="$OUT/maktab-$STAMP"
mkdir -p "$DEST"
SUMS="db.dump files.tar"
SOURCE_INFO="null"

if [ "$MODE" = "docker" ]; then
  . scripts/lib-compose.sh
  COMPOSE=$(compose_cmd)
  $COMPOSE exec -T postgres pg_dump -U maktab -d maktab -Fc --no-owner > "$DEST/db.dump"
  $COMPOSE exec -T backend sh -c 'if [ -d /data/files ]; then tar -C /data -cf - files; else tar -cf - -T /dev/null; fi' > "$DEST/files.tar"
  if [ "$INCLUDE_INDEX" = "1" ] && shamela_enabled; then
    # Jeda pengindeksan tidak diperlukan: commit Tantivy atomik, berkas segmen tidak diubah setelah ditulis.
    $COMPOSE exec -T backend tar -C /data -cf - shamela > "$DEST/shamela-index.tar"
    SUMS="$SUMS shamela-index.tar"
  fi
  if shamela_enabled; then
    dir=$(grep -E '^SHAMELA_HOST_DIR=' deploy/.env | cut -d= -f2-)
    file=$(grep -E '^SHAMELA_FILE=' deploy/.env | cut -d= -f2-); file=${file:-maktabah.db}
    SHAMELA_DB="$dir/$file"
  fi
else
  : "${DATABASE_URL:?set DATABASE_URL}"
  PG_BIN=${PG_BIN:-}
  "${PG_BIN:+$PG_BIN/}pg_dump" -Fc --no-owner -d "$DATABASE_URL" -f "$DEST/db.dump"
  DATA_DIR=${DATA_DIR:-./data}
  if [ -d "$DATA_DIR/files" ]; then tar -C "$DATA_DIR" -cf "$DEST/files.tar" files; else tar -cf "$DEST/files.tar" -T /dev/null; fi
  if [ "$INCLUDE_INDEX" = "1" ] && [ -d "$DATA_DIR/shamela" ]; then
    tar -C "$DATA_DIR" -cf "$DEST/shamela-index.tar" shamela
    SUMS="$SUMS shamela-index.tar"
  fi
fi

if [ -n "${SHAMELA_DB:-}" ] && [ -f "$SHAMELA_DB" ]; then
  SOURCE_INFO="{\"path\":\"$SHAMELA_DB\",\"bytes\":$(stat -c %s "$SHAMELA_DB"),\"mtime\":$(stat -c %Y "$SHAMELA_DB")}"
fi

( cd "$DEST" && sha256sum $SUMS > SHA256SUMS )
echo "{\"created\":\"$STAMP\",\"mode\":\"$MODE\",\"include_index\":$([ -f "$DEST/shamela-index.tar" ] && echo true || echo false),\"shamela_source\":$SOURCE_INFO}" > "$DEST/manifest.json"
echo "Backup selesai: $DEST ($(du -sh "$DEST" | cut -f1))"

# Retensi
ls -1dt "$OUT"/maktab-* 2>/dev/null | tail -n +$((KEEP + 1)) | xargs -r rm -rf

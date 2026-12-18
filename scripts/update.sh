#!/usr/bin/env bash
# Update = deploy versi terbaru setelah git pull. Backup otomatis dibuat lebih dulu.
#   git pull && PROFILE=small scripts/update.sh
# Membuat backup terlebih dahulu (bila sudah berjalan), membangun image
# bertag versi git, lalu menjalankan ulang layanan. Migrasi database
# dijalankan otomatis oleh backend saat start.
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE=${PROFILE:-small}
VERSION=${MAKTAB_VERSION:-$(git rev-parse --short HEAD 2>/dev/null || date +%Y%m%d%H%M)}
COMPOSE="docker compose -f deploy/docker-compose.yml --env-file deploy/.env --env-file deploy/profiles/$PROFILE.env"
[ -f deploy/.env ] || { echo "deploy/.env belum ada (salin dari deploy/.env.example)"; exit 1; }
if $COMPOSE ps --status running | grep -q postgres; then
  MODE=docker scripts/backup.sh
fi
export MAKTAB_VERSION=$VERSION
$COMPOSE build
$COMPOSE up -d
echo "Deploy versi $VERSION (profil $PROFILE). Status:"
$COMPOSE ps
echo "Catat versi sebelumnya untuk rollback: MAKTAB_VERSION=<versi> scripts/deploy.sh"

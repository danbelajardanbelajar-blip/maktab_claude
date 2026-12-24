# shellcheck shell=bash
# Dipakai bersama oleh deploy.sh, update.sh, backup.sh, restore.sh.
# Susun perintah `docker compose` yang konsisten:
#   - override Syamilah ditambahkan bila SHAMELA_HOST_DIR diisi di deploy/.env;
#   - override khusus server (mis. port untuk nginx host) ditambahkan bila
#     deploy/docker-compose.local-nginx.yml ada di server itu;
#   - profil sumber daya ditambahkan bila PROFILE diset (small|high).

shamela_enabled() {
  grep -Eq '^SHAMELA_HOST_DIR=[^[:space:]]+' deploy/.env 2>/dev/null
}

compose_cmd() {
  local cmd="docker compose -f deploy/docker-compose.yml"
  if shamela_enabled; then
    cmd="$cmd -f deploy/docker-compose.shamela.yml"
  fi
  if [ -f deploy/docker-compose.local-nginx.yml ]; then
    cmd="$cmd -f deploy/docker-compose.local-nginx.yml"
  fi
  cmd="$cmd --env-file deploy/.env"
  if [ -n "${PROFILE:-}" ]; then
    cmd="$cmd --env-file deploy/profiles/$PROFILE.env"
  fi
  echo "$cmd"
}

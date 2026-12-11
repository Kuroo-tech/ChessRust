#!/usr/bin/env bash
set -euo pipefail
docker_client=(docker --host=unix:///var/run/docker.sock)
image='docker.io/library/postgres@sha256:69bacad2d537e24ac7f3e54cf875c3f0c2e8a985a40db3f63d27ab777748cd67'
container=$("${docker_client[@]}" run --detach --rm --pull=never \
  -p 127.0.0.1::5432 --tmpfs /var/lib/postgresql/data \
  -e POSTGRES_HOST_AUTH_METHOD=trust "$image")
trap '"${docker_client[@]}" stop "$container" >/dev/null' EXIT
for ((attempt = 0; attempt < 60; attempt++)); do
  if "${docker_client[@]}" exec "$container" pg_isready -h localhost -U postgres >/dev/null 2>&1; then
    break
  fi
  sleep 1
done
"${docker_client[@]}" exec "$container" pg_isready -h localhost -U postgres
"${docker_client[@]}" exec "$container" postgres --version
address=$("${docker_client[@]}" port "$container" 5432/tcp)
case "$address" in
  127.0.0.1:*) ;;
  *) echo "Unexpected PostgreSQL binding" >&2; exit 1 ;;
esac
CHESSRUST_TEST_DATABASE_URL="postgres://postgres@$address/postgres" \
  cargo test -p chess-server --features postgres-spike --locked --test postgres -- --ignored

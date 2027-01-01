#!/usr/bin/env bash
# Installs and updates as a person would: mini-pc.test.sh <image>. Uses the names karaoke and keyup.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
export KARAOKE_IMAGE="$1"
fail() { echo "FAILED: $*" >&2; docker logs --tail 30 karaoke >&2 || true; exit 1; }
id_of() { docker exec karaoke stat -c %i /data/karaoke.db; }
clean() { docker rm -f karaoke keyup karaoke-before >/dev/null 2>&1 || true; docker volume rm -f karaoke keyup >/dev/null 2>&1 || true; }
clean
trap clean EXIT

out="$(bash "$here/mini-pc.sh" </dev/null)"; echo "$out"
grep -q 'Setup code' <<<"$out" || fail "no setup code"
url="$(grep -o 'http://[0-9.]*:7800' <<<"$out" | head -1)"
curl -fsS "$url/" | grep -q '<div id="app"' || fail "no website at $url"
curl -fsS "$url/api/v1/info" | grep -q "\"$url\"" || fail "the QR code would not have $url"
echo "ok: installed"

before="$(id_of)"
bash "$here/mini-pc.sh" </dev/null >/dev/null
[ "$(id_of)" = "$before" ] || fail "the update lost the data"
[ -z "$(docker ps -aq -f name=karaoke-before)" ] || fail "the old container is still there"
echo "ok: updated"

# An update that does not start brings the old version back.
printf 'FROM %s\nENTRYPOINT ["false"]\n' "$1" | docker build -q -t karaoke-broken - >/dev/null
if KARAOKE_IMAGE=karaoke-broken bash "$here/mini-pc.sh" </dev/null >/dev/null 2>&1; then fail "a broken version counts as installed"; fi
[ "$(docker inspect -f '{{.Config.Image}} {{.State.Running}}' karaoke)" = "$1 true" ] || fail "the old version is not back"
[ "$(id_of)" = "$before" ] || fail "going back lost the data"
echo "ok: a broken update is undone"

# The instructions from before.
clean
docker run -d --name keyup -p 7950:7800 -e KARAOKE_ALLOW_HOST=karaoke.example -v keyup:/data "$1" >/dev/null
for _ in $(seq 60); do docker exec keyup test -f /data/karaoke.db && break; sleep 1; done
before="$(docker exec keyup stat -c %i /data/karaoke.db)"
bash "$here/mini-pc.sh" </dev/null >/dev/null
[ "$(id_of)" = "$before" ] || fail "moving from keyup lost the data"
docker exec karaoke printenv KARAOKE_ALLOW_HOST | grep -qx karaoke.example || fail "a setting was lost"
curl -fsS http://127.0.0.1:7950/api/v1/info >/dev/null || fail "the port has changed"
echo "ok: moved from the old name"

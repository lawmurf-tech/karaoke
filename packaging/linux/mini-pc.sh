#!/usr/bin/env bash
# Installs or updates Karaoke Anything on a Linux server, such as a mini PC. Needs Docker.
#   curl -fsSL https://raw.githubusercontent.com/lawmurf-tech/karaoke-anything/main/packaging/linux/mini-pc.sh | bash
# Run the same command again to update. Songs, accounts and settings are kept.
# KARAOKE_FOLDER=/path/to/folder keeps them in a folder instead of a Docker volume (first time only).
set -euo pipefail
say() { printf '%s\n' "$*"; }
die() { printf '%s\n' "$*" >&2; exit 1; }

main() {
  local image="${KARAOKE_IMAGE:-ghcr.io/lawmurf-tech/karaoke-anything:latest}" docker=(docker) old="" name data line i log code
  local port="${KARAOKE_PORT:-7800}" options=() kept=()
  [ "$(uname -s)" = Linux ] || die "This script is for Linux. On Windows, download the zip from the releases page."
  case "$(uname -m)" in x86_64 | aarch64 | arm64) ;; *) die "This needs a 64-bit Intel, AMD or ARM processor, not $(uname -m)." ;; esac
  command -v docker >/dev/null || die "Docker is not installed. Install it with the line below, then run this again:
  curl -fsSL https://get.docker.com | sudo sh"
  if ! docker info >/dev/null 2>&1; then
    command -v sudo >/dev/null && sudo docker info >/dev/null || die "Docker does not answer. Is it running? Try: sudo systemctl start docker"
    docker=(sudo docker)
  fi

  # Earlier instructions used the name keyup. Whatever is there keeps its data and its settings.
  for name in karaoke keyup; do
    if "${docker[@]}" container inspect "$name" >/dev/null 2>&1; then
      [ -z "$old" ] || die "There are two containers, karaoke and keyup. Remove the one you do not use, then run this again."
      old="$name"
    fi
  done
  data="${KARAOKE_FOLDER:-karaoke}"
  if [ -n "$old" ]; then
    line="$("${docker[@]}" inspect -f '{{index .Config.Labels "com.docker.compose.project"}}' "$old")"
    [ -z "$line" ] || die "Karaoke Anything was started with Docker Compose here. Update it in that folder with:
  docker compose pull && docker compose up -d"
    data="$("${docker[@]}" inspect -f '{{range .Mounts}}{{if eq .Destination "/data"}}{{if eq .Type "volume"}}{{.Name}}{{else}}{{.Source}}{{end}}{{end}}{{end}}' "$old")"
    [ -n "$data" ] || die "The container $old has no data folder that could be kept, so nothing was changed."
    line="$("${docker[@]}" port "$old" 7800/tcp 2>/dev/null | head -1 || true)"
    [ -z "$line" ] || port="${KARAOKE_PORT:-${line##*:}}"
    while IFS= read -r line; do
      case "$line" in
        KARAOKE_PORT=*) port="${KARAOKE_PORT:-${line#*=}}" ;;
        KARAOKE_*) kept+=(-e "$line") ;;
      esac
    done < <("${docker[@]}" inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$old")
  elif command -v ss >/dev/null && [ -n "$(ss -Hltn "sport = :$port")" ]; then
    die "Another program already uses port $port. Choose another one: KARAOKE_PORT=7900 before bash."
  elif [[ "$data" = /* ]]; then
    # The server does not run as root, only as the user 1000.
    "${docker[@]}" run --rm --user 0 --entrypoint sh -v "$data:/data" "$image" -c 'chown 1000:1000 /data'
  fi
  if "${docker[@]}" info -f '{{range $k, $v := .Runtimes}}{{$k}} {{end}}' | grep -qw nvidia; then options+=(--gpus all); fi

  say "Downloading Karaoke Anything …"
  "${docker[@]}" pull "$image" >/dev/null || "${docker[@]}" image inspect "$image" >/dev/null || die "The download did not work. Nothing was changed."
  if [ -n "$old" ]; then
    "${docker[@]}" stop -t 30 "$old" >/dev/null
    "${docker[@]}" rename "$old" karaoke-before
  fi
  back() {
    "${docker[@]}" logs --tail 20 karaoke >&2 || true
    "${docker[@]}" rm -f karaoke >/dev/null 2>&1 || true
    if [ -n "$old" ]; then
      "${docker[@]}" rename karaoke-before "$old" && "${docker[@]}" start "$old" >/dev/null
      die "The new version did not start, so the one from before is running again."
    fi
    die "Karaoke Anything did not start. The reason is above."
  }
  # The network of the computer itself, so that the QR code, phones and Jellyfin get the right address.
  # Visitors from a tunnel on this computer must not count as its owner.
  "${docker[@]}" run -d --name karaoke --restart unless-stopped --network host "${options[@]}" "${kept[@]}" \
    -e KARAOKE_PORT="$port" -e KARAOKE_UNTRUSTED_LOOPBACK=true -v "$data:/data" "$image" >/dev/null || back
  for ((i = 0; ; i++)); do
    "${docker[@]}" exec karaoke curl -fsS "http://127.0.0.1:$port/api/v1/info" >/dev/null 2>&1 && break
    [ "$i" -lt 60 ] || back
    sleep 1
  done
  [ -z "$old" ] || "${docker[@]}" rm karaoke-before >/dev/null

  line="$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1)"
  say "" "Karaoke Anything is running. Open this on any device at home:" "  http://${line:-$(hostname)}:$port"
  if ! "${docker[@]}" exec karaoke curl -fsS "http://127.0.0.1:$port/api/v1/info" | grep -q '"setup_done":true'; then
    for ((i = 0; i < 20; i++)); do
      log="$("${docker[@]}" logs karaoke 2>&1)"
      code="$(grep 'Setup code' <<<"$log" | tail -1 || true)"
      [ -z "$code" ] || break
      sleep 0.5
    done
    say "" "${code:-The setup code is in: docker logs karaoke}"
  fi
  if command -v ufw >/dev/null && { systemctl is-active --quiet ufw; } 2>/dev/null; then
    say "" "The firewall ufw is on. If other devices cannot connect, allow them:" "  sudo ufw allow $port/tcp" "  sudo ufw allow 7843/tcp"
  fi
}
# In a function, so that nothing runs if the download of this script stops half-way.
main "$@"

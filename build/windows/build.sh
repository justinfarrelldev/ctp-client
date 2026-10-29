#!/usr/bin/env bash
# Debian/Linux entry point; native dependencies and Rust stay inside Docker.
# Optional first argument: x64 (default) or x86. Never touch protected scripts/.
set -euo pipefail
arch=${1:-x64}
case "$arch" in x64|x86) ;; *) echo 'Usage: bash build/windows/build.sh [x64|x86]' >&2; exit 2 ;; esac
if [ "$#" -gt 1 ]; then echo 'Too many arguments' >&2; exit 2; fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if ! command -v docker >/dev/null 2>&1; then
  if [ ! -f /etc/debian_version ]; then
    echo 'Install Docker Engine (or Docker Desktop Linux containers), then rerun.' >&2
    exit 1
  fi
  echo 'Docker is missing; installing Debian docker.io (sudo may prompt).'
  if [ "$(id -u)" -eq 0 ]; then admin=(); else admin=(sudo); fi
  "${admin[@]}" apt-get update
  "${admin[@]}" apt-get install -y docker.io
  if command -v systemctl >/dev/null 2>&1; then "${admin[@]}" systemctl start docker; fi
fi
docker=(docker)
# A fresh Debian installation need not add the user to the privileged docker group.
if ! docker info >/dev/null 2>&1; then
  if [ -f /etc/debian_version ] && command -v sudo >/dev/null 2>&1 && sudo docker info >/dev/null 2>&1; then
    docker=(sudo docker)
  else
    echo 'Start Docker and grant this shell access to it, then rerun.' >&2
    exit 1
  fi
fi
image="ctp-client-windows:$arch"
"${docker[@]}" build --platform linux/amd64 --build-arg "ARCH=$arch" -t "$image" "$root/build/windows"
revision=$(git -C "$root" rev-parse HEAD 2>/dev/null || printf unknown)
container=$("${docker[@]}" create --platform linux/amd64 \
  --mount "type=bind,source=$root,target=/src,readonly" \
  --mount type=volume,target=/work \
  --env "CTP_BUILD_REVISION=$revision" --env "CTP_BUILD_JOBS=${CTP_BUILD_JOBS:-2}" "$image")
trap '"${docker[@]}" rm -fv "$container" >/dev/null' EXIT
"${docker[@]}" start -a "$container"
status=$("${docker[@]}" inspect --format '{{.State.ExitCode}}' "$container")
if [ "$status" != 0 ]; then echo "Windows build failed ($status)" >&2; exit "$status"; fi
mkdir -p "$root/dist/windows-$arch"
"${docker[@]}" cp "$container:/out/." "$root/dist/windows-$arch/"
echo "Windows runtime ZIP, sources and SHA256: $root/dist/windows-$arch/"

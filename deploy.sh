#!/bin/bash
set -Eeuo pipefail

cd "$(dirname "$0")"
image=ghcr.io/dfrommi/rusty-home
commit_hash=$(git rev-parse --short=8 HEAD)
remote_build_dir=/root/build/rusty-home

docker_build_args=
if (($# > 0)); then
  printf -v docker_build_args ' %q' "$@"
fi

rsync -az --relative --delete \
  -e 'ssh -o RequestTTY=no -o RemoteCommand=none' \
  Cargo.toml Cargo.lock Dockerfile.runtime \
  app/{Cargo.toml,src} \
  lib/{macro,infrastructure}/{Cargo.toml,src} \
  "home:${remote_build_dir}/"

ssh -o RequestTTY=no -o RemoteCommand=none home "cd '${remote_build_dir}' && \
  cargo build --release --locked && \
  rm -rf .runtime-build && \
  mkdir .runtime-build && \
  cp target/release/app .runtime-build/app && \
  docker build${docker_build_args} \
    -f Dockerfile.runtime \
    -t ${image}:latest \
    -t ${image}:${commit_hash} \
    .runtime-build"

# Publish the revision before moving the registry's latest tag.
docker --context home push "${image}:${commit_hash}"
docker --context home push "${image}:latest"

# The build already loaded the image on the Compose host.
ssh -o RequestTTY=no -o RemoteCommand=none home "cd /opt/stacks/smart-home && docker compose up -d --pull never rusty-home"

docker --context home logs -f rusty-home

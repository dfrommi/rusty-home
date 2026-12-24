#!/bin/bash
set -Eeuo pipefail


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
    -t ghcr.io/dfrommi/rusty-home:latest \
    -t ghcr.io/dfrommi/rusty-home:${commit_hash} \
    .runtime-build"

docker --context home push ghcr.io/dfrommi/rusty-home:latest
docker --context home push ghcr.io/dfrommi/rusty-home:"${commit_hash}"

ssh -o RequestTTY=no -o RemoteCommand=none home "cd /opt/stacks/smart-home && docker compose pull rusty-home && docker compose up -d rusty-home"



docker --context home logs -f rusty-home

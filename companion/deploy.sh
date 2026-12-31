#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm build

# Publish the HTML last. Keep hashed assets for clients with an older page open.
remote=/opt/companion
ssh -o RequestTTY=no -o RemoteCommand=none home "mkdir -p $remote"
rsync -az -e 'ssh -o RequestTTY=no -o RemoteCommand=none' --exclude=/index.html dist/ "home:$remote/"
rsync -az -e 'ssh -o RequestTTY=no -o RemoteCommand=none' dist/index.html "home:$remote/"

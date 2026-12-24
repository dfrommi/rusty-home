#!/usr/bin/env bash
set -Eeuo pipefail

cd "$(dirname "$0")/.."
work="$PWD/.home-data"
mkdir -p -m 700 "$work"
rm -f "$work/backup-start.utc"
started=$(date -u '+%FT%TZ')
scripts/backup_live_sqlite_db.sh "$work/home.sqlite"
scripts/export_sqlite_to_parquet.sh "$work/home.sqlite" "$work/parquet"
printf '%s\n' "$started" > "$work/backup-start.utc"
printf 'Parquet: %s/parquet\nBackup started: %s\n' "$work" "$started"

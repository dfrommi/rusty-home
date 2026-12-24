#!/usr/bin/env bash
set -Eeuo pipefail

# Copy a consistent SQLite backup from the live home host.
# Usage: scripts/backup_live_sqlite_db.sh TARGET_FILE

if [[ $# -ne 1 ]]; then
    printf 'Usage: %s TARGET_FILE\n' "$0" >&2
    exit 2
fi

target=$1
target_dir=$(dirname "$target")
target_name=$(basename "$target")
if [[ ! -d "$target_dir" ]]; then
    printf 'Target directory does not exist: %s\n' "$target_dir" >&2
    exit 1
fi

temporary_file=$(mktemp "${target_dir}/.${target_name}.tmp.XXXXXX")
cleanup() {
    rm -f "$temporary_file"
}
trap cleanup EXIT

ssh home 'set -Eeuo pipefail
    db=/opt/stacks/smart-home/rusty-home/db/rusty_home.sqlite
    backup=$(mktemp /tmp/rusty-home-backup.XXXXXX)
    trap '\''rm -f "$backup"'\'' EXIT
    sqlite3 "$db" ".backup $backup"
    cat "$backup"
' > "$temporary_file"

mv -f "$temporary_file" "$target"
trap - EXIT
printf 'Backup saved to %s\n' "$target"

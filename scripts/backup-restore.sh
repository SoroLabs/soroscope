#!/usr/bin/env bash
set -euo pipefail
cmd="${1:-}"
case "$cmd" in
  backup)
    dest="${2:?Usage: $0 backup <dest_dir>}"
    src="${SOROSCOPE_DATA_DIR:-./data}"
    mkdir -p "$dest"
    tar -czf "$dest/soroscope-backup.tar.gz" -C "$src" .
    echo "Backup written to $dest/soroscope-backup.tar.gz"
    ;;
  restore)
    archive="${2:?Usage: $0 restore <archive> <target_dir>}"
    target="${3:?Usage: $0 restore <archive> <target_dir>}"
    mkdir -p "$target"
    tar -xzf "$archive" -C "$target"
    echo "Restored to $target"
    ;;
  *)
    echo "Usage: $0 {backup|restore} ..."
    exit 1
    ;;
esac
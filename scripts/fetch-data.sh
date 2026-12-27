#!/usr/bin/env bash
# Compatibility entry point for scripts/setup.sh and "make fetch-data".
# Only look at the player's local files. Never fetch, modify or unpack a client.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA="${WOW_DATA:-${WOW_DATA_DIR:-$ROOT/wow-data}/Data}"
if [[ -d "$DATA/Data" ]]; then
    DATA="$DATA/Data"
fi

shopt -s nocaseglob nullglob
for name in terrain patch model texture wmo interface fonts dbc; do
    files=("$DATA"/"$name".[Mm][Pp][Qq])
    if [[ ${#files[@]} -eq 0 || ! -s "${files[0]}" ]]; then
        printf 'Missing %s.MPQ in %s. Set WOW_DATA to your local WoW 1.12.1 Data directory.\n' "$name" "$DATA" >&2
        exit 1
    fi
done
if [[ "${1:-}" == "--path" ]]; then
    printf '%s\n' "$DATA"
else
    printf 'Local client archives found in %s\n' "$DATA"
fi

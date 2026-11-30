#!/usr/bin/env bash
# Moves models between the game's code and the Blender files. See models/README.md.
#
#   models/pipeline.sh sync     dump every code-built model and bring the .blend files up to date
#   models/pipeline.sh export   write the models edited in Blender to data/models/*.glb, then
#                               list what the game will draw from them
#   models/pipeline.sh open [ships|landscape|characters]
#
# BLENDER overrides where Blender is (default: the macOS app, then `blender` on PATH).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
libraries=(ships landscape characters)

blender="${BLENDER:-}"
if [[ -z "$blender" ]]; then
  if [[ -x /Applications/Blender.app/Contents/MacOS/Blender ]]; then
    blender=/Applications/Blender.app/Contents/MacOS/Blender
  else
    blender="$(command -v blender || true)"
  fi
fi
[[ -n "$blender" ]] || { echo "Blender not found: set BLENDER" >&2; exit 1; }

# Runs Blender quietly: our scripts' lines on success, the whole log on failure.
run() {
  local log
  log="$(mktemp)"
  if "$blender" "$@" >"$log" 2>&1; then
    grep -vE "^(Blender [0-9]|Read blend|Blender quit|Saved \"|Info: |[0-9:.]+ +blend +\||$)" "$log" || true
    rm -f "$log"
  else
    cat "$log" >&2
    rm -f "$log"
    echo "Blender failed: $*" >&2
    exit 1
  fi
}

case "${1:-}" in
  sync)
    cargo run --release --quiet -- --export-models work/models
    for lib in "${libraries[@]}"; do
      run -b --factory-startup --python-exit-code 1 -P models/blender/sync.py -- \
        "work/models/$lib.glb" "models/$lib.blend"
    done
    ;;
  export)
    for lib in "${libraries[@]}"; do
      [[ -f "models/$lib.blend" ]] || continue
      run -b "models/$lib.blend" --python-exit-code 1 -P models/blender/export.py
    done
    cargo run --release --quiet -- --list-models
    ;;
  open)
    open -a "$(dirname "$(dirname "$(dirname "$blender")")")" "models/${2:-ships}.blend" 2>/dev/null \
      || "$blender" "models/${2:-ships}.blend" &
    ;;
  *)
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
    exit 1
    ;;
esac

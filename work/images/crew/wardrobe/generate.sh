#!/bin/bash
# Paint one officer's ten wardrobe stages. Usage: generate.sh <id> <painted ref> <cutout ref> <post colour words> "<who>" "<kit>" "<backdrop>"
set -u
id=$1; painted=$2; cutout=$3; post=$4; who=$5; kit=$6; backdrop=$7
here=$(cd "$(dirname "$0")" && pwd)
out=$here/$id; mkdir -p "$out"
grep -v '^#' "$here/stages.txt" | while IFS='|' read -r n stage; do
  [ -z "$n" ] && continue
  stage=${stage//\{post\}/$post}
  printf -v nn '%02d' "$n"
  prompt="Semi-realistic painterly character portrait for a game's crew card, in the painting style of the first attached image: grounded realistic anatomy and bone structure with only a hint of anime in the eyes, detailed painterly rendering of wool, leather, silk, brass and skin, real atmospheric light. $who Keep her face, hair, skin and build exactly as in the attached images: this is one of a series of ten portraits of the same person. Tall portrait canvas, waist-up, body turned three-quarter, eyes about a quarter of the way down, the whole head and any headgear inside the frame with a little headroom, face clearly readable at small size. Background: a soft, out-of-focus painterly backdrop of $backdrop, muted and darkening to a deep navy vignette at the edges so the figure stands out. WARDROBE STAGE $n OF 10 in her career, from a plain junior officer (stage 1) to a living legend (stage 10); every stage is grander and more daring than the last. This stage: $stage Her signature kit, restyled to suit the stage: $kit. An original fictional navy: deep navy-blue wool, crimson accents, an original anchor-and-laurel crest, and a thin teal ribbon (the cruiser Breakwater's colour) somewhere on the uniform. Tasteful, no cleavage, no fanservice. No text, no logos, no frame, no border, no real-world national insignia."
  echo "$nn|$prompt" >> "$out/prompts.txt"
  echo "$nn|$prompt"
done | while IFS='|' read -r nn prompt; do
  printf '%s\0%s\0' "$nn" "$prompt"
done | xargs -0 -n2 -P5 sh -c '~/.claude/skills/image/generate.sh -o "'"$out"'/stage-$0.png" -s 1024x1536 -i "'"$painted"'" -i "'"$cutout"'" -- "$1" > "'"$out"'/stage-$0.log" 2>&1; echo "stage $0: $(tail -1 "'"$out"'/stage-$0.log")"'

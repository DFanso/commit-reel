#!/usr/bin/env bash
# Side-by-side check: the reference recording (left) next to our render (right).
#
#   scripts/compare.sh <ours.mp4> [reference.mp4]
#
# Writes out/compare.mp4 (540x960 per side, 25 fps, our audio). The reference's
# loading screen (0-3.2 s) and ad slide (88.9-99.6 s) are cut out, and its summary
# is trimmed to 10.4 s, so both sides start at our year slide and run 96.1 s.
# A timestamp in our timeline is burned in at the bottom for stepping through.
set -euo pipefail

ours=${1:?usage: scripts/compare.sh <ours.mp4> [reference.mp4]}
root=$(cd "$(dirname "$0")/.." && pwd)
ref=${2:-$root/reference/site-story.mp4}
out=$root/out/compare.mp4
font=$root/assets/fonts/JetBrainsMono[wght].ttf

[[ -f $ours ]] || { echo "no such file: $ours" >&2; exit 1; }
[[ -f $ref ]] || { echo "reference not found: $ref (local only, not in git)" >&2; exit 1; }
command -v ffmpeg >/dev/null || { echo "ffmpeg not found on PATH" >&2; exit 1; }
mkdir -p "$root/out"

# Reference cut points (seconds in the recording).
LOAD_END=3.2   # loading screen ends, year slide starts
AD_START=88.9  # languages ends, ad starts
AD_END=99.6    # ad ends, summary starts
SUMMARY=10.4   # summary length kept, so both sides are 96.1 s

# Escape the font path for the filtergraph (brackets, colons).
fontesc=$(printf '%s' "$font" | sed -e 's/\\/\\\\/g' -e 's/:/\\:/g' -e "s/'/\\\\'/g")

ffmpeg -hide_banner -loglevel error -y -i "$ref" -i "$ours" -filter_complex "
[0:v]split[r1][r2];
[r1]trim=start=$LOAD_END:end=$AD_START,setpts=PTS-STARTPTS[ra];
[r2]trim=start=$AD_END:duration=$SUMMARY,setpts=PTS-STARTPTS[rb];
[ra][rb]concat=n=2:v=1:a=0,fps=25,scale=540:960,setsar=1[ref];
[1:v]fps=25,scale=540:960:flags=lanczos,setsar=1[us];
[ref][us]hstack=inputs=2:shortest=1,
drawtext=fontfile='$fontesc':text='%{pts\:flt}':x=w-tw-12:y=h-th-12:fontsize=22:fontcolor=white:box=1:boxcolor=black@0.6:boxborderw=6[v]
" -map '[v]' -map '1:a?' -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p -c:a aac -b:a 128k -shortest "$out"

echo "wrote $out"

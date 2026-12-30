#!/usr/bin/env bash
# Film a demo: play demos/<name>/script.txt in the app, write its frames, and make <name>.mp4 of
# them with Blender. A demo of more than one run has a directory in it for each run after the first,
# with a script and settings of its own, and they are joined. See demos/README.md.
#
#     demos/record.sh solar-system          the film
#     demos/record.sh solar-system 60       a picture for every 60th frame, and no film
#
# BLENDER is Blender's program, if `blender` is not found. The frames take some 5 GB for a while.
set -euo pipefail
cd "$(dirname "$0")/.."
name=${1:?which demo?}
every=${2:-1}
demo="demos/$name"
[ -f "$demo/script.txt" ] || { echo "there is no $demo/script.txt" >&2; exit 2; }
app=target/release/physics-sandbox
[ -f "$app" ] || [ -f "$app.exe" ] || { echo "build it first: cargo build --release" >&2; exit 2; }
frames="target/demo-frames/$name"
mkdir -p "$frames"
rm -f "$frames"/*.png "$frames"/log*.txt
root=$(pwd -W 2>/dev/null || pwd)
# The demo itself, then each part of it that has a directory of its own, one after the other.
part=0
for script in "$demo"/script.txt "$demo"/*/script.txt; do
    [ -f "$script" ] || continue
    here=$(dirname "$script")
    shots="$frames/part"
    mkdir -p "$shots"
    log="$frames/log$part.txt"
    RGA_DEMO="${here#demos/}" RGA_DEMO_FRAMES="$root/$shots" RGA_DEMO_EVERY="$every" \
        RGA_CONFIG="$root/$here" RGA_VSYNC=off "$app" $(sed -n 's/^# run: //p' "$script") 2>&1 | tee "$log"
    if grep -q "ERROR" "$log"; then echo "the app reported an error: no film" >&2; exit 1; fi
    for shot in "$shots"/*.png; do mv "$shot" "$frames/$part$(basename "$shot")"; done
    rmdir "$shots"
    part=$((part + 1))
done
[ "$every" = 1 ] || { echo "$(ls "$frames" | grep -c png) pictures in $frames"; exit 0; }
rm -f "$demo.mp4" "$demo.mp4.log"
"${BLENDER:-blender}" --background --factory-startup --python "$root/demos/encode.py" -- \
    "$root/$frames" "$root/$demo.mp4"
until [ -f "$demo.mp4.log" ]; do sleep 1; done
said=$(cat "$demo.mp4.log")
rm -f "$demo.mp4.log"
[ "$said" = ok ] || { echo "$said" >&2; exit 1; }
rm -f "$frames"/*.png
ls -la "$demo.mp4"

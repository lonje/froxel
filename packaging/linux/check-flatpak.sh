#!/usr/bin/env bash
# Capture the installed Flatpak on the CI runner's isolated X server only.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true ]]
openbox >/dev/null 2>&1 &
app=com.lonje.Froxel
flatpak run --env=LIBGL_ALWAYS_SOFTWARE=1 "$app" --version | grep -F "${TAG#v}"
flatpak run --env=LIBGL_ALWAYS_SOFTWARE=1 "$app" &
pid=$!
trap 'flatpak kill "$app" || true' EXIT
window=$(timeout 90 xdotool search --sync --onlyvisible --limit 1 --name 'Froxel')
xdotool windowactivate --sync "$window"
xdotool key alt+F10
sleep 5
flatpak ps --columns=application | grep -Fx "$app"
ffmpeg -nostdin -loglevel error -f x11grab -video_size 1280x800 -framerate 20 -i "$DISPLAY" \
  -t 14 -c:v libx264 -preset veryfast -pix_fmt yuv420p -movflags +faststart check.mp4 &
capture=$!
sleep 2
xdotool mousemove 520 415 mousedown 3
for x in $(seq 520 6 850); do
  xdotool mousemove "$x" "$((415 - (x - 520) / 3))"
  sleep 0.06
done
xdotool mouseup 3 mousemove 605 415 click --repeat 2 4
sleep 1
xdotool click 1
sleep 1
xdotool key ctrl+z
wait "$capture"
kill -0 "$pid"
ffprobe -v error -show_entries stream=width,height,duration check.mp4

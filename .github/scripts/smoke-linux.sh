#!/usr/bin/env bash
# Starts the program, waits for its window, takes a picture, and closes it.
# Usage: smoke-linux.sh <program> <picture.png>
set -euo pipefail

app=$1
picture=$2
name=$(sed -n 's/^name = "\(.*\)"$/\1/p' app.toml | head -n 1)

# Only a window manager passes on the request to close a window.
openbox &
manager=$!
trap 'kill "$manager" 2>/dev/null || true' EXIT

setsid "$app" &
group=$!

found=
for _ in $(seq 60); do
  if wmctrl -l | grep -qF " $name"; then
    found=1
    break
  fi
  sleep 1
done
sleep 3
import -window root "$picture" || true
if [[ -z $found ]]; then
  echo "The window \"$name\" did not appear" >&2
  exit 1
fi

# The same request that the button in the title bar sends.
wmctrl -F -c "$name"
for _ in $(seq 15); do
  pgrep -g "$group" >/dev/null || { echo 'Started and closed without leftovers'; exit 0; }
  sleep 1
done
echo 'These processes are still running:' >&2
pgrep -ag "$group" >&2
exit 1

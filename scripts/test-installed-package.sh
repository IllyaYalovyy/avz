#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
/usr/bin/avz --version
/usr/bin/avz --help
/usr/bin/avz presets
/usr/bin/avz probe assets/fixtures/tone-tagged.mp3
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -m 700 "$work/runtime"
export XDG_RUNTIME_DIR="$work/runtime"
cp assets/fixtures/tone-tagged.mp3 "$work/song.mp3"
/usr/bin/avz render "$work/song.mp3" --sample 300ms --adapter software --codec "${1:-x264}"
ffprobe -v error -show_entries stream=codec_type -of csv=p=0 "$work/song.mp4" | grep -x video
ffprobe -v error -show_entries stream=codec_type -of csv=p=0 "$work/song.mp4" | grep -x audio

#!/bin/bash
# film.sh <script.txt> [more arguments for the program]
# Records the script in the background and looks the result over: length, size, a contact sheet with one picture a second.
# The script names its film itself: `record a.mp4 1920x1080 60`. Everything goes to $OUT, by default <target folder>/out.
# SIZE=2560x1440 is the window (1600 x 900 units), NOW the evening of the example shelf; the rest as in play.sh.
HERE="$(cd "$(dirname "$0")" && pwd)"
NAME="$(basename "$(dirname "$HERE")")"
case "$HERE" in */gpui/*/desktop) ;; *) NAME=desktop ;; esac
export OUT="${OUT:-${ORBIT_TARGET:-C:/Temp/orbit-gpui-$NAME}/out}"
script="$1"; shift
[ -f "$script" ] || { echo "film.sh <script.txt>: there is no $script"; exit 2; }
script="$(cygpath -m "$(realpath "$script")")"
LONGEST="${LONGEST:-1500}" "$HERE/play.sh" "@$script" --size "${SIZE:-2560x1440}" --now "${NOW:-20261222,20:14}" "$@"
for film in $(sed 's/#.*//' "$script" | tr ';' '\n' | sed -n 's/^ *record \([^ ]*\.mp4\).*/\1/p'); do
  at="$OUT/$film"; [ -f "$at" ] || { echo "$film: no film"; continue; }
  ffprobe -v error -select_streams v -show_entries stream=codec_name,pix_fmt,width,height,avg_frame_rate,nb_frames:format=duration,size -of default=nw=1:nk=0 "$at" | tr '\n' ' '; echo
  ffmpeg -v error -y -i "$at" -vf "fps=1,scale=480:-1,tile=6x12:padding=6" -frames:v 1 "${at%.mp4}-sheet.png" && echo "${at%.mp4}-sheet.png"
done

#!/bin/bash
# play.sh "<steps>" [more arguments]      SHELF=mine takes the books of the owner, otherwise the example
# Plays the built program in the background, without touching mouse, keyboard or other windows, and closes it.
# Pictures go to $OUT, by default <target folder>/out. DATA=<folder> takes other shelves, EXE=<file> another build.
# The program writes into its data folder, so it gets a fresh copy each time, of this shelf only; KEEP=1 goes on with the last one. Two plays at the same
# time need two copies: AS=<name> for one of them. EMPTY=1 begins without any book, as a person does.
HERE="$(cd "$(dirname "$0")" && pwd)"
NAME="$(basename "$(dirname "$HERE")")"
case "$HERE" in */gpui/*/desktop) ;; *) NAME=desktop ;; esac
TARGET="${ORBIT_TARGET:-C:/Temp/orbit-gpui-$NAME}"
OUT="${OUT:-$TARGET/out}"
# The shelves for trials are private and lie outside of the sources; a copy of a helper has its own beside the program.
DATA="${DATA:-$HERE/../data}"; [ -d "$DATA" ] || DATA="${ORBIT_REPO:-$HERE/..}/reference/desktop-data"
mkdir -p "$OUT"
steps="$1"; shift
COPY="$TARGET/play/${AS:-one}"
if [ -z "$KEEP" ] || [ ! -d "$COPY" ]; then
  rm -rf "$COPY"; mkdir -p "$COPY"
  if [ -n "$EMPTY" ]; then
    SHELF="${SHELF:-mine}"
  else
    find "$DATA" -maxdepth 1 -type f -exec cp {} "$COPY/" \;
    cp -r "$DATA/${SHELF:-example}" "$COPY/"
  fi
fi
COPY="$(cygpath -m "$COPY")"
timeout "${LONGEST:-90}" "${EXE:-$TARGET/release/orbit-desktop.exe}" --background --out "$OUT" \
  --data "$COPY" --shelf "${SHELF:-example}" --play "$steps; quit" "$@" --size 1440x900

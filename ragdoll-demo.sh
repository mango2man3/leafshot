#!/bin/sh
set -eu
cargo build --release --locked
cd pool
../target/release/leafshot ragdoll.json pool.zip silent.mp4
ffmpeg -n -loglevel error -i silent.mp4 -i pool.wav -c:v copy -c:a aac -b:a 192k -movflags +faststart Pool-Ragdoll.mp4

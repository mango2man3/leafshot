#!/bin/sh
set -eu
cargo build --release --locked
for scene in voxelta voxelta-glass voxelta-stream; do
    target/release/leafshot "$scene.json" cow.zip "$scene.mp4"
done
ffmpeg -n -v error -i voxelta.mp4 -i voxelta-glass.mp4 -i voxelta-stream.mp4 -filter_complex "
[0:v]drawtext=fontfile=fonts/DejaVuSans-Bold.ttf:text='01   CLASSIC':fontsize=20:x=32:y=30:fontcolor=white:box=1:boxcolor=0x091e35@0.9:boxborderw=12[a];
[1:v]drawtext=fontfile=fonts/DejaVuSans-Bold.ttf:text='02   GLASS':fontsize=20:x=32:y=30:fontcolor=white:box=1:boxcolor=0x091e35@0.9:boxborderw=12[b];
[2:v]drawtext=fontfile=fonts/DejaVuSans-Bold.ttf:text='03   EMITTERS':fontsize=20:x=32:y=30:fontcolor=white:box=1:boxcolor=0x091e35@0.9:boxborderw=12[c];
[a][b][c]concat=n=3:v=1:a=0[out]" -map '[out]' -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -movflags +faststart VoxelTA-Water.mp4

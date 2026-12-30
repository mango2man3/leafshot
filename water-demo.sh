#!/bin/sh
set -eu
cargo build --release --locked
target/release/leafshot voxel.json cow.zip voxel.mp4
target/release/leafshot realistic.json cow.zip realistic.mp4
ffmpeg -n -v error -i voxel.mp4 -i realistic.mp4 -filter_complex "[0:v]drawbox=x=20:y=18:w=164:h=42:c=0x091e35@0.9:t=fill,drawbox=x=20:y=18:w=5:h=42:c=0x55f3ce:t=fill,drawtext=fontfile=fonts/DejaVuSans-Bold.ttf:text='01   VOXEL':fontsize=20:x=39:y=31:fontcolor=white[a];[1:v]drawbox=x=20:y=18:w=204:h=42:c=0x091e35@0.9:t=fill,drawbox=x=20:y=18:w=5:h=42:c=0x57cfff:t=fill,drawtext=fontfile=fonts/DejaVuSans-Bold.ttf:text='02   PARTICLES':fontsize=20:x=39:y=31:fontcolor=white[b];[a][b]vstack,drawbox=x=0:y=538:w=iw:h=4:c=0x091e35:t=fill[out]" -map '[out]' -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -movflags +faststart Water-Test.mp4

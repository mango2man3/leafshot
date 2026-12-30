# Leafshot Animate

Create original voxel shorts with the Rust Leafshot renderer. The [skill guide](skills/leafshot-animate/SKILL.md) covers staging, animation, effects, preview checks and final delivery.

## Quick start

Use Linux with Python 3.12+, Rust 1.85+, Cargo, a C toolchain, Mesa EGL and FFmpeg with libx264 and ffprobe. Cargo may download dependencies on first build.

```sh
tool=skills/leafshot-animate/scripts/render.py
python3 "$tool" init my-shot
python3 "$tool" render my-shot/grove.json my-shot/cow.zip preview.mp4 --preview
python3 "$tool" render my-shot/grove.json my-shot/cow.zip final.mp4
```

Edit the extracted JSON and source in my-shot. Pick a fresh filename for every render. See my-shot/README.md for the scene reference and my-shot/src for the Rust implementation. The bundled source snapshot omits build outputs, old companion scripts and prerecorded audio. Use the commands above for silent examples. Only render trusted scene files and shaders.

## Install

Copy the whole skills/leafshot-animate folder into your personal skills directory. Keep its assets and scripts together. The renderer source, samples and upstream license notices are in assets/leafshot.tar.xz.

---
name: leafshot-animate
description: Create, edit, render and verify voxel animations with the Leafshot Rust engine. Use for Leafshot scenes, skin-based character shorts, In This Town episodes set in a voxel world, block builds, physics gags, mob choreography, summoned images and shader showcases.
---

# Leafshot Animate

Deliver a finished animation when asked for a video. Use the Rust renderer for the 3D action. Keep existing user projects and custom assets intact. For a requested engine change, edit source in the working project, test it and render a scene that demonstrates it.

## Set up

Resolve TOOL to the absolute path of scripts/render.py beside this guide. Run in writable project space. The bundled assets/leafshot.tar.xz contains engine source, licenses, packs, samples and scene documentation. For a fresh project run:

    python3 "$TOOL" init shot

Use a new directory. For an existing Leafshot checkout use its project root instead. Check Python 3.12+, Rust 1.85+, Cargo, a C linker, Mesa EGL, ffmpeg with libx264 and ffprobe. On headless Linux use Mesa software rendering if needed. The first build needs a Cargo cache or dependency access. Only use trusted scene code and GLSL. Do not run arbitrary project scripts.

Read the relevant sections of shot/README.md and inspect one working example before editing. The snapshot omits old helper scripts and audio. Use the render commands below instead. Select the pack paired with the example.

| Task | Scene | Pack |
| --- | --- | --- |
| Player pose, timed skins, items | wave.json, swaps.json, items.json | demo.zip |
| Mob AI, doors, moving blocks | ai.json, doors.json, physics.json | demo.zip |
| Custom models | imports.json | moon.zip |
| TNT and particles | blast.json | blast.zip |
| Schematic builds and tags | construction.json | cow.zip |
| Leafish motion, circle and sun shadows | grove.json, hybrid.json, cascades.json | cow.zip |
| GLSL on a limb or a block | effects.json | cow.zip |
| Throwable pictures and hand holds | summon.json | cow.zip |
| Water | voxel.json, realistic.json, voxelta.json | cow.zip |
| Player impacts and recovery | pool/ragdoll.json | pool/pool.zip |

## Stage the shot

1. Map the request into timed beats. For a story, write the action, camera and dialogue for each beat. Use the requested format. Otherwise choose 30 fps, landscape for demos or vertical for social shorts. For narrated town episodes use first-person present-tense narration, British eSpeak and short timed captions unless directed otherwise. Let the viewer see each cause before the reaction.
2. Copy a close example beside its original so relative asset paths work. Use the requested skin when available. The project includes me144.png and pool/deco.png. Keep texture slots, dimensions, UVs and proportions consistent. Use separate JSON files for hard cuts. Use even dimensions and set seconds to an integer number of frames divided by fps.
3. Use Y up and block units. Track keys are [seconds,x,y,z]. Rotation uses degrees. Keep keys sorted. Aim the camera target at the action and avoid a vertical sightline. Set leafish true for automatic walking or use explicit joint tracks for choreography. Keep shadows and image effects optional.
4. Align contact before enabling ragdoll. Time release just before impact, with recovery near the landing. Pair image_only physics bodies with matching images entries. Give each moving prop a plausible anchor and check occlusion. Confirm casts, handoffs and reactions in actual frames.

## Render and verify

    python3 "$TOOL" render shot/grove.json shot/cow.zip preview.mp4 --preview
    python3 "$TOOL" render shot/grove.json shot/cow.zip check.mp4 --zfight
    python3 "$TOOL" render shot/grove.json shot/cow.zip final.mp4

Substitute the working scene and matching pack. Use fresh output names. Preview limits the long side to 480 and frame rate to 8. For short contacts check at final fps. Inspect a contact sheet and specific frames around cuts, impacts and reveals. For example:

    ffmpeg -v error -i preview.mp4 -vf "fps=2,scale=240:-2,tile=4x4" -frames:v 1 review.jpg

Sample later sections separately for longer clips. Fix clipping, stretched blocks, unreadable poses and camera jumps. Use --zfight when checking depth ties. Inspect the sidecar report and fix unintended overlapping faces. Keep diagnostics off the final unless requested, including the scene-level zfight setting.

The renderer writes silent H.264 video. For multiple shots use matching dimensions and fps, concatenate in story order and mux requested dialogue, captions and effects. Verify the final file with ffprobe, inspect beginning, action and ending, and check audio sync when present. Deliver the requested video and any requested editable files. Report material limitations. After Rust changes run cargo test --locked --release from the project and smoke-test the affected GPU path.

# Spatial audio

Add an `audio` array to a scene to render a stereo AAC soundtrack. The following fragment uses a local sound effect attached to actor 0 and a second clip moving from left to right. Supply your own audio files next to the scene.

```json
{
  "audio": [
    {"file":"steps.wav","actor":0,"at":0.2,"duration":3,"loop":true,"gain":0.65},
    {"file":"flyby.wav","position":[[1,-5,2,0],[3,5,2,0]],"at":1,"radius":4,
     "gain":[[1,0],[1.2,0.8],[2.8,0.8],[3,0]]}
  ]
}
```

- `file` names a readable local clip. Relative paths resolve against the scene directory. FFmpeg decodes the first audio stream to mono at 48 kHz. Repeated files share the decoded samples.
- `at` sets the cue start in scene seconds. `offset` skips seconds at the beginning of the clip. Both default to zero. `duration` caps playback in seconds. With `loop: true`, the clip repeats from the offset until duration or scene end.
- `actor` uses a zero-based index and follows the rendered root after AI and physics. `position` accepts a static [x,y,z] or a track of [scene time,x,y,z]. Actor selection takes priority. Omit both for centered audio that stays at a constant distance.
- `radius` defaults to 8 blocks. A source one radius away sounds about 3 dB quieter. Listener position and orientation follow the camera, including lens movement. Panning uses equal-power stereo. It does not simulate walls, reverb, Doppler shifts or propagation delay.
- `gain` accepts a nonnegative linear multiplier or [scene time,value] keys. Levels interpolate between frames. Clip starts and ends are sample-timed. Add gain fades for hard clip boundaries.

FFmpeg copies the rendered video into the final MP4 without another video encode. The mixer reduces peaks above 0.95 across the full mix. Without cues, rendering follows the original silent path. For long videos, allow memory for decoded clips and about 23 MB per minute of output, plus temporary disk space for the video. Use a fresh output filename.

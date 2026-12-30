# Camera effects

Add this optional top-level object next to the existing camera and target tracks.

```json
"lens": {
  "fov": [[0,48.7],[2,67],[4,38]],
  "roll": [[0,0],[2,-6],[4,0]],
  "bob": 0.04,
  "pace": 1.9,
  "shake": [[0,0],[1.9,0],[2,1.5],[2.6,0]]
}
```

| Property | Meaning | Default |
| --- | --- | --- |
| fov | Vertical field of view in degrees, clamped to 5–160 | 0.85 radians (about 48.7°) |
| roll | Degrees of image rotation, positive counterclockwise | 0 |
| bob | Vertical camera excursion in blocks, with a smaller lateral sway | 0 |
| pace | Constant steps per second, 0–12 | 1.8 |
| shake | Maximum vibration angle per axis in degrees | 0 |

All properties except pace accept a constant or a list of increasing [seconds, value] keys. Values interpolate linearly and hold at either end. To stop bobbing or shaking, key the amplitude back to zero. The view is computed from absolute scene time so seeking and re-rendering give the same result. A frame rate of 24 fps or higher works best for shake.

Feature reference: [Horizon camera](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/camera.rs). This independent implementation uses scene tracks for creative control. It does not require a game client, player velocity or damage events.

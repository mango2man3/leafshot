# Camera overlays

Render the 12-second example with `cargo run --release --locked -- screen.json demo.zip screen.mp4`. The demonstration pairs a spyglass mask with animated lens zoom, then cycles through underwater distortion, frost, flames and a portal. Use one effect or combine several.

Add an optional top-level object to any Leafshot scene.

```json
"screen": {
  "vignette": 0.35,
  "underwater": [[0,0],[1,1],[3,1],[4,0]],
  "fire": 0,
  "frost": 0,
  "portal": 0,
  "spyglass": 0
}
```

Every parameter takes a number from zero to one or a sorted array of time in seconds and intensity pairs. Set the first key to zero intensity for a delayed start. Values hold outside the keyed interval. The spyglass masks the edges. Animate [lens.fov](LENS.md) to control magnification.

The CPU pass runs after weather and in-engine labels, before Z-fighting diagnostics. It covers the entire image, including first-person items. Keep captions sharp by adding them after rendering. Effects are timed by the scene. Entering water or catching fire does not turn them on automatically. No additional textures are needed.

Feature references in Horizon include [screen effects](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/screen_effects.rs) and [HUD overlays](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/hud_overlays.rs). All patterns are generated directly in Rust for Leafshot.

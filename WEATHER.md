# Animated weather

Run `cargo run --release --locked -- weather.json demo.zip weather.mp4` from the project root. The example uses the original robot scene. Optional top-level weather settings follow.

```json
"weather": {
  "rain": [[0,0],[1,1],[3,0]],
  "snow": [[3,0],[5,1]],
  "wind": 3,
  "floor": 0,
  "clouds": 0.55,
  "fog": 0.045,
  "color": [0.66,0.75,0.84],
  "flash": [[1.9,0],[2,0.5],[2.15,0]]
}
```

Rain, snow, cloud cover and flash accept 0–1 values or linearly interpolated [seconds,value] keys. Wind controls horizontal slant in blocks per second. Fog is exponential density per block of view depth. Wind and fog also accept keys. Floor is a fixed world Y cutoff. Color is the fog RGB tint. Omit weather to skip the pass entirely.

Particles are deterministic and depth tested against the world. Clouds use a drifting sky plane. This is a visual pass after rendering. It can tint overlays and first-person props, uses [optional roof detection](ROOFS.md) without biome detection, and adds no water to a liquid simulation. Flash brightens the frame without a lightning mesh. The pass reads the depth buffer and uses extra CPU time.

## Reference

Feature comparison with [Horizon](https://github.com/horizon-rust/horizon/tree/main/crates/horizon-client-render/src) (weather.rs, fog.rs, clouds.rs). These effects use independent Rust implementations designed for Leafshot's OpenGL pipeline. No Horizon code, game textures or binaries are bundled.

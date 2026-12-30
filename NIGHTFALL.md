# Nightfall

Run `cargo run --release --locked -- nightfall.json demo.zip nightfall.mp4` from the repository root. The twelve-second example combines a moving shelter, evening rain, moonrise, snow and a pair of colored lamps. All new controls are optional.

- [Camera animation](LENS.md) covers zoom, shake, bob and roll. The model, water, image, label, sky and precipitation passes share the view. Cascaded shadow bounds follow the field of view.
- [Sky](SKY.md) animates the clock, sun, stars and lunar phases. The clock also scales the existing sun brightness for the world and water.
- [Weather](WEATHER.md) supports [moving shelters](ROOFS.md).

## Local lights

Add this top-level array to follow the first actor with a warm lamp.

```json
"lights": [
  {"actor":0,"position":[[0,0.5,1,0.65]],"color":[1,0.44,0.09],
   "radius":4,"intensity":[[0,0],[2,1.1]]}
]
```

Omit actor for a world-space position. With an actor, the position is an offset along world axes from its animated root. A lamp uses a fixed radius in blocks and RGB color. Its intensity can be constant or keyed. The eight nearest active lamps illuminate textured geometry with quadratic falloff. They do not cast shadows, test walls or illuminate the separate water shader. Sky and weather are depth-based effects, so translucent overlays may require separate compositing.

The lighting feature draws on the idea of moving emitters in [Horizon dynamic lights](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/dynamic_light.rs). Leafshot uses its own Rust and GLSL implementations.

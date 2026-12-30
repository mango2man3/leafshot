# Celestial sky

The optional top-level `celestial` object fills pixels at the far depth plane with an animated sky. Fog and clouds can layer over the sky. All fields accept a number or sorted `[seconds, value]` keys. The clock wraps every 24 hours. Animate through midnight using 23 to 25 for a two-hour span.

```json
"celestial": {
  "hour": [[0, 16.8], [4, 18.25], [8, 20], [12, 23]],
  "azimuth": 0,
  "moon_azimuth": 180,
  "phase": 0,
  "stars": 1
}
```

Face toward negative Z, slightly above the horizon, for this example. The optional 180-degree lunar offset places the rising moon in the same shot as the setting sun. Omit the offset for an opposite moon.

| Control | Default | Meaning |
| --- | --- | --- |
| hour | 12 | Local time. Sunrise at 6, sunset at 18. |
| azimuth | 0 | Sunset direction in degrees, from negative Z toward positive X. |
| moon_azimuth | 0 | Extra rotation of the lunar orbit around world Y in degrees. |
| phase | 0 | Full at 0, last quarter at 2, new at 4, first quarter at 6, full again at 8. |
| stars | 1 | Night star brightness, from 0 to 1. |
| sun_size | 0.054 | Apparent radius in approximate radians, from 0 to 0.18. Zero disables the sun disc and halo. |
| moon_size | 0.048 | Apparent radius in approximate radians, from 0 to 0.18. Zero hides the moon. |

The sky follows camera rotation and ignores translation. The clock scales scene and water lighting. Shadow direction remains under scene control. A closed skybox mesh hides the sky. The CPU pass uses the scene depth buffer, so flat overlays drawn without depth need separate compositing.

Feature reference: [Horizon sky environment](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/environment.rs). The gradient, orbits, moon shading and seeded star field are original Leafshot code and require no texture downloads.

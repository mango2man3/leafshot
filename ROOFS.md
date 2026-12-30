# Sheltered precipitation

Set `weather.roofs` to `true` to keep rain and snow out of covered areas. The default is off. This fragment shows a retracting shelter built from four adjoining roof panels.

```json
{
  "weather": {"rain": 1, "roofs": true},
  "groups": [
    {
      "position": [[0,0,0,0], [2,0,0,0], [4,8,0,0]],
      "boxes": [[[-4,4,-4], [2,0.25,8], 0, [4,1,1]]]
    }
  ]
}
```

Each particle center needs an unobstructed vertical path to the sky. A group can block precipitation even if its roof sits above the frame. Position, rotation and adjacent repeats follow the rendered group. Set `"blocks_weather": false` on a group to let rain and snow pass through its boxes.

Only scene group boxes provide shelter. Transparent texels and partly vanishing groups still block weather until the entire group vanishes. Imported models, schematic builds and independent physics bodies need matching group boxes if they should provide cover. Wind changes where particles fall, while shelter uses vertical exposure. This visual check does not simulate runoff, accumulation or splashes.

The design references Horizon's [weather columns](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-client-render/src/weather.rs). Leafshot uses its own oriented box intersection for animated geometry.

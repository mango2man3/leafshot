# Afterglow

From the Leafshot root, render to fresh filenames.

```sh
cargo run --locked --release -- afterglow.json demo.zip afterglow.mp4
cargo run --locked --release -- mechanisms.json demo.zip mechanisms.mp4
```

Afterglow uses blast.wav beside the JSON. Watch for the stone cracking on the left, the animated light tile on the right and the moving perimeter. Listen on headphones for the cue moving across the camera. Mechanisms is a silent close-up.

## Surface controls

The following fields work on groups drawn together, rigged characters and item props. Assign a separate group to isolate one block. Scalar tracks are numbers or sorted [seconds,value] pairs between zero and one.

| Setting | Result |
| --- | --- |
| cracks | Ten procedural fracture stages. Animate back to zero to repair, or pair with a vanish event to break apart. |
| glint | Moving violet highlight across the texture coordinates. |
| emission | Restores texture brightness in dark areas. Use a light for illumination of nearby geometry. |
| emission_mask | Optional fixed material slot supplying brightness times alpha as the emission mask. Use a declared grayscale tile for selective glow. |

Humanoid actors can wear original segmented gear. Add `"armor":{"helmet":2,"chest":1,"legs":1,"boots":4,"glint":[[0,0],[2,1]]}` to the actor. Each number is a scene material index. Omit individual pieces to hide them. Armor follows the existing six-joint rig and has a separate glint track. This uses block materials, without an external equipment pack parser.

## Connected surfaces

Set `"connected":{"2":[2,4,4,3]}` on a group. For every unit cube with original tile 2, each face checks coplanar neighbours of the same original tile within that group. Index the variant array by adding 1 for left, 2 for right, 4 for up and 8 for down in face UV space. Omitted or null entries retain the base tile. The example decorates ends with tile 4 and interiors with tile 3. The table is evaluated once at mesh creation, including repeated boxes. It does not parse CTM packs or recompute on physics contacts.

## Border and mechanisms

Set `"border":{"center":[0,0,0],"radius":[[0,12],[5,6]],"height":4,"opacity":0.45,"color":[0.1,0.8,1]}` at the scene root. Radius is the square's half-width. The base is at center Y. Radius and opacity accept tracks. Zero radius disables the wall. It is a visual boundary with depth occlusion and no collision.

The blocks array accepts three additional kinds. The piston lifts its head one block. The bell pivots on its support. The twist_box raises and rotates its lid. Use the same events, source links, proximity controls, duration and easing as doors. A bell needs alternating true and false events to rock repeatedly. These mechanisms animate visually without applying rigid-body forces.

## More scene controls

- [Spatial sound](AUDIO.md) follows actors and camera movement.
- [Panorama skyboxes](SKYBOX.md) support rotation and opacity.
- [Post-processing chains](POST.md) run after the [screen overlays](SCREEN.md).
- [Nightfall](NIGHTFALL.md) documents lights, sky, camera and weather controls.
- A scene with a circular floating deck may specify `"raft":{"radius":9,"depth":1.1,"mass":78,"water_density":0.68,"passenger_mass":2.45}`. Use the first liquid's fill and waves. Groups with on_deck true ride the deck. Actor tracks provide moving loads. Water forces drive the deck without feedback to the water. Set RAFT_LOG to a CSV filename to record the motion.
- A trail_cells entry such as `{"actor":0,"slot":5,"tile":1,"center":[2,0,1]}` changes the designated texture slot at first foot contact. Reserve a separate material slot for each tile that must change independently.

## Scope

This covers the nine animation areas in the comparison with [Horizon client rendering](https://github.com/horizon-rust/horizon/tree/main/crates/horizon-client-render/src). The implementation is independent. Its scene controls do not reproduce Horizon's game runtime, asset loaders or full set of block entities.

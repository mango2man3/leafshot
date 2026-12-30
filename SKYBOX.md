# Panoramic skyboxes

Place an equirectangular image beside the scene JSON, then add this top-level setting.

```json
"skybox": {
  "image": "panorama.png",
  "rotation": [[0, 0], [8, 90]],
  "opacity": [[0, 0], [1, 1], [7, 1], [8, 0]]
}
```

Use a 360° by 180° panorama, ideally a 2:1 PNG or JPEG. The renderer loads the image once relative to the scene directory. The center faces negative Z at zero rotation. The top points up. The left and right edges meet behind the camera, with bilinear sampling across the seam. Key positive rotation in degrees to move the panorama center toward positive X. Values can exceed 360 for multiple turns. Camera translation does not move the sky.

Rotation defaults to zero degrees and opacity defaults to 1. Both accept constants or sorted time/value keys. PNG alpha and opacity blend the panorama over the procedural celestial sky when enabled, or over the scene's sky color otherwise. Weather appears above the panorama. Foreground geometry keeps its own pixels. A panorama does not illuminate objects or supply reflections.

The feature was inspired by Horizon’s custom sky layers. This implementation reads a single equirectangular image and does not parse resource-pack skybox definitions.

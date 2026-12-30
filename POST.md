# Ordered post-processing

Put a `post` array at the scene root to process the complete frame after screen effects. Each pass processes the previous pass's RGB output in display space and keeps alpha intact. This example adds a soft glow, briefly separates the color channels on impact, then fades to monochrome.

```json
"post": [
  {"type":"bloom","amount":0.35,"threshold":0.68,"radius":6},
  {"type":"chromatic","amount":[[0,0],[1.9,0],[2,1],[2.35,0]],"radius":4},
  {"type":"grayscale","amount":[[0,0],[4,0],[5,1]]}
]
```

Use a number or increasing [seconds, value] keys for each numeric parameter. Keys interpolate linearly. An omitted amount gives full strength. Zero skips the pass. Amount runs from 0 to 1. Radius defaults to 4 pixels, rounded and limited to 0–128. Pixelate uses at least one pixel.

| Type | Effect |
| --- | --- |
| bloom | Adds blurred highlights. Threshold selects the minimum brightness from 0 to 1, default 0.7. Radius controls spread. |
| blur | A separable box blur with repeated edges and a window of 2 × radius + 1 pixels per axis. |
| chromatic | Offsets red and blue horizontally by radius in opposite directions. |
| pixelate | Samples the center of each square of side radius. |
| outline | Darkens edges where neighboring colors differ. |
| grayscale | Reduces the image to luminance. |
| invert | Reverses the red, green and blue channels. |
| sepia | Applies a warm brown color matrix. |

The CPU filters affect everything already drawn, including name tags. Every pass rounds and clips to 8-bit RGB. Bloom uses visible highlights, without HDR recovery. Omit the array for untouched output.

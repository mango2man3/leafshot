// Scroll a cyan pulse across the surface in world space.
float band = fract(world.y * 5.0 - time * 1.8);
vec3 ink = mix(vec3(.015,.10,.39),vec3(.0,.91,1.),band);
if (band > .79) ink = vec3(.79,1.,1.);
return vec4(mix(color.rgb,ink,intensity),color.a);

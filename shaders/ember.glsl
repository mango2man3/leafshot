// Gold fissures on a red pixel grid.
vec3 cell = floor(world * 15.);
float v = fract(sin(dot(cell,vec3(9.3,17.4,5.1))) * 365.6 + time * .85);
vec3 ink = mix(vec3(.52,.015,.06),vec3(1.,.41,.01),v);
if (v > .75) ink = vec3(1.,.93,.34);
return vec4(mix(color.rgb,ink,intensity),color.a);

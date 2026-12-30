float edge = max(abs(uv.x-.5),abs(uv.y-.5));
if (edge>.457) return vec4(.5+.5*sin(time*8.+uv.y*8.),.86,1.,1.);
return color;

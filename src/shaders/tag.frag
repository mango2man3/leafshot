#version 330 core
uniform sampler2D mask;
uniform vec4 ink, paper;
uniform float opacity, phase;
uniform bool bubble;
in vec2 uv;
out vec4 color;
void main(){
 vec2 size=vec2(textureSize(mask,0)), p=uv*size;
 float tail=bubble?16.:0.;
 vec2 halfBox=vec2(size.x,size.y-tail)*.5;
 float radius=bubble?18.:5.;
 vec2 q=abs(p-halfBox)-halfBox+radius;
 float d=length(max(q,0.))+min(max(q.x,q.y),0.)-radius;
 if(bubble && p.y>=size.y-tail-1.) d=min(d,abs(p.x-halfBox.x)-.85*(size.y-p.y));
 float bg=paper.a*(1.-smoothstep(-1.,1.,d));
 float fg=texture(mask,uv).r*ink.a;
 vec3 rgb=phase<0.?ink.rgb:.61+.39*cos(6.28318*(uv.x*.75-phase+vec3(0.,.667,.333)));
 float a=fg+bg*(1.-fg);
 color=vec4((rgb*fg+paper.rgb*bg*(1.-fg))/max(a,.00001),a*opacity);
}

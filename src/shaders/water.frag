#version 330 core
in vec3 world,norm;
out vec4 color;
uniform vec3 eye,tint,sky;
uniform float alpha,day;
uniform bool smoothSurface;
uniform int cubeStyle;
uniform sampler2D background;
uniform float clockTime;
float lqH(vec3 p) { p = fract(p * 0.3183099 + 0.1); p *= 17.0; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float lqN(vec3 x) { vec3 i = floor(x), f = fract(x); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(lqH(i), lqH(i + vec3(1, 0, 0)), f.x), mix(lqH(i + vec3(0, 1, 0)), lqH(i + vec3(1, 1, 0)), f.x), f.y),
             mix(mix(lqH(i + vec3(0, 0, 1)), lqH(i + vec3(1, 0, 1)), f.x), mix(lqH(i + vec3(0, 1, 1)), lqH(i + vec3(1, 1, 1)), f.x), f.y), f.z); }
float ripple(vec3 p){return lqN(p*9.+vec3(clockTime*.5,0.,-clockTime*.4))*.5;}
void main(){
 vec3 v=normalize(eye-world),n=normalize(norm);
 if(dot(n,v)<0.)n=-n;
 vec3 light=normalize(vec3(-.45,.8,.32));
 if(cubeStyle==1){
   float diffuse=.68+.39*max(0.,dot(n,light));
   color=vec4(tint*diffuse*sqrt(length(norm))*(.2+.8*day),alpha);
   return;
 }
 if(cubeStyle==2){
   float e=.02,f=ripple(world);
   vec3 grad=(vec3(ripple(world+vec3(e,0,0)),ripple(world+vec3(0,e,0)),ripple(world+vec3(0,0,e)))-f)/e;
   n=normalize(n-.018*grad);
   float F=.02037+.97963*pow(1.-clamp(dot(n,v),0.,1.),5.);
   vec3 ray=refract(-v,n,1./1.333);
   vec2 screen=vec2(textureSize(background,0));
   vec2 uv=gl_FragCoord.xy/screen;
   vec2 projected=vec2(dot(ray+v,normalize(dFdx(world))),dot(ray+v,normalize(dFdy(world))));
   vec3 backdrop=texture(background,clamp(uv+projected*.034,.002,.998)).rgb;
   vec3 trans=backdrop*mix(vec3(.49,.77,1.),tint,.5);
   vec3 reflectColor=mix(sky,vec3(1.),.18);
   float highlight=pow(max(0.,dot(reflect(-v,n),light)),85.);
   vec3 glass=mix(mix(trans,tint,.29),reflectColor,.18+F*.8)+highlight*.75;
   color=vec4(glass*sqrt(length(norm))*(.35+.65*day),alpha);
   return;
 }
 vec3 r=reflect(-v,n);
 float fresnel=pow(1.-max(0.,dot(n,v)),3.);
 vec3 base=tint*(.62+.33*max(n.y,0.)+.18*max(dot(n,light),0.));
 if(!smoothSurface){
   vec3 axis=abs(n);
   vec2 p=axis.y>.5?world.xz:(axis.x>.5?world.zy:world.xy);
   vec2 q=floor(p*13.);
   float z=fract(sin(dot(q,vec2(23.13,71.77)))*7823.);
   base+=vec3(.05,.11,.14)*step(.88,z);
 }else{
   base+=vec3(.0,.11,.13)*max(0.,n.y);
 }
 vec3 ambient=mix(vec3(.08,.22,.35),sky,clamp(r.y*1.8+.5,0.,1.));
 vec3 rgb=mix(base,ambient,.09+.63*fresnel);
 float spec=max(dot(r,light),0.);
 rgb+=vec3(1.,.99,.86)*(.26*pow(spec,12.)+.88*pow(spec,100.));
 rgb+=vec3(.42,.6,.62)*pow(1.-abs(r.y),14.)*.36;
 color=vec4(rgb*(.2+.8*day),mix(alpha,1.,fresnel*.65));
}

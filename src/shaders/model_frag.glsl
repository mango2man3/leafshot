in vec3 worldPos;
uniform int lampCount;
uniform vec4 lampPos[8];
uniform vec3 lampTint[8];
vec3 localLight(){
 vec3 result=vec3(0.);
 for(int i=0;i<lampCount;i++){
   float attenuation=max(0.,1.-distance(worldPos,lampPos[i].xyz)/lampPos[i].w);
   result+=lampTint[i]*attenuation*attenuation;
 }
 return result;
}
uniform vec4 surfaceStyle;
uniform int emissionMask;
float fractures(vec2 uv){
 vec2 p=floor(uv*32.)/8.;
 vec2 cell=floor(p);
 float first=100.,second=100.;
 for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++){
   vec2 k=cell+vec2(x,y);
   vec2 delta=k+fract(sin(vec2(dot(k,vec2(21.5,57.4)),dot(k,vec2(72.1,17.3))))*2048.)-p;
   float d=dot(delta,delta);
   second=min(second,max(first,d)); first=min(first,d);
 }
 return second-first;
}
uniform float flash;
uniform float hurtTint;
uniform vec3 shadowEye;
uniform bool softContact;
uniform vec4 feet[64];
uniform int footCount;
uniform vec2 pixelStyle;
float pixelShadow(vec3 lighting){
 vec3 normal=normalize(cross(dFdx(worldPos),dFdy(worldPos)));
 if(normal.y<.96)return 1.;
 float shade=0.;
 for(int i=0;i<footCount;i++){
   vec3 d=worldPos-feet[i].xyz;
   if(d.y>.07||d.y< -3.) continue;
   if(softContact){
     vec3 offset=feet[i].xyz-shadowEye;
     float rangeFade=max(0.,1.-dot(offset,offset)/256.);
     float heightFade=clamp(1.+d.y*.5,0.,1.);
     float radius=length(d.xz)*2./feet[i].w;
     float light=clamp(dot(lighting,vec3(.333333)),0.,1.);
     shade=max(shade,(1.-smoothstep(.12,1.,radius))*rangeFade*heightFade*light);
     continue;
   }
   vec2 cell=floor((d.xz/feet[i].w+.5)*pixelStyle.x)+.5;
   float r=length(cell/pixelStyle.x-.5)*2.;
   float ink=r>.99?0.:(r>.86?.56:(r>.66?.85:1.));
   shade=max(shade,ink*(1.-smoothstep(.02,3.,-d.y)));
 }
 return 1.-pixelStyle.y*shade;
}
uniform mat4 sunVP;
uniform int sunPass;
uniform vec2 shadowParams;
uniform vec3 toSun;
uniform sampler2DArray sunDepth;
uniform mat4 layerVP[4], cameraMatrix;
uniform float splits[4],overlap;
uniform int cascadeCount;
float shadowAt(mat4 vp,int layer,vec3 normal){
 vec3 uv=(vp*vec4(worldPos,1.)).xyz*.5+.5;
 float cosA=clamp(abs(dot(normal,toSun)),.08,1.);
 float slope=sqrt(max(0.,1.-cosA*cosA))/cosA;
 float stepSize=1./float(textureSize(sunDepth,0).x);
 float bias=shadowParams.y*stepSize*(.1+.56*slope);
 if(any(lessThan(uv,vec3(0.)))||any(greaterThan(uv,vec3(1.))))return 1.;
 float shaded=0.;
 for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){
   float depth=texture(sunDepth,vec3(uv.xy+vec2(x,y)*stepSize,float(layer))).r;
   shaded+=float(uv.z-bias>depth);
 }
 float edge=max(abs(uv.x-.5),abs(uv.y-.5));
 return 1.-shadowParams.x*(cascadeCount==0?1.-smoothstep(.45,.5,edge):1.)*shaded/9.;
}
// Camera-depth selection and blend adapted from Bevy v0.15.3 shadows.wgsl (MIT).
float sunlight(){
 vec3 n=normalize(cross(dFdx(worldPos),dFdy(worldPos)));
 if(cascadeCount==0)return shadowAt(sunVP,0,n);
 float d=-(cameraMatrix*vec4(worldPos,1.)).z;
 for(int i=0;i<cascadeCount;i++){
    if(d>splits[i])continue;
    float value=shadowAt(layerVP[i],i,n);
    float start=splits[i]*(1.-overlap);
    if(d<=start)return value;
    float next=1.;
    if(i+1<cascadeCount) next=shadowAt(layerVP[i+1],i+1,n);
    return mix(value,next,(d-start)/(splits[i]-start));
 }
 return 1.;
}
in vec3 localUV;
flat in vec4 fx;
uniform sampler2DArray textures;
uniform vec4 colorMul[10];

flat in int tiled;
flat in int gearPart;
uniform float armorGlint;
in vec4 vColor;
in vec4 vTextureInfo;
in vec2 vTextureOffset;
in float vAtlas;
in vec3 vLighting;
in float vID;

out vec4 fragColor;

#include lookup_texture

void main() {
	if(vTextureInfo.x < -1.5){fragColor=vColor*colorMul[int(vID)];fragColor.rgb*=1.+localLight();if(sunPass==2)fragColor.rgb*=sunlight();return;}
 if(vTextureInfo.x < 0.0){fragColor=vec4(0.06,0.04,0.12,0.42*(1.0-smoothstep(0.17,0.5,length(vTextureOffset/256.0-vec2(0.5)))));return;}
 float rim=0.;
 if(fx.x>=1.)discard;
 if(fx.x>0.){
 float coord=localUV[int(abs(fx.z))-1];if(fx.z<0.)coord=1.-coord;
 if(fx.y==1.){if(coord<fx.x)discard;rim=1.-smoothstep(0.,.035,coord-fx.x);}
 if(fx.y==2.||fx.y==5.){
 vec3 cell=floor(clamp(localUV,0.,.9999)*fx.w);
 float h=fract(sin(dot(cell,vec3(13.71,7.37,39.11)))*43758.5453);
 if(h<fx.x)discard;
 rim=1.-smoothstep(0.,.065,h-fx.x);
 }
 }
 vec4 col = atlasTexture();
	if (col.a <= 0.05) discard;
	col *= vColor;
	vec3 base=col.rgb;
 col.rgb *= vLighting + localLight();
	fragColor = col * colorMul[int(vID)];fragColor.rgb=mix(fragColor.rgb,vec3(1.),flash);
 fragColor.rgb=mix(fragColor.rgb,vec3(.33,1.,.91),rim);
 fragColor.rgb=mix(fragColor.rgb,vec3(1.,0.,0.),hurtTint);
 if(fx.y==4.)fragColor.a*=1.-fx.x;
 if(sunPass==1 && fragColor.a<.5)discard;
 if(sunPass==2)fragColor.rgb*=sunlight();
 if(footCount>0)fragColor.rgb*=pixelShadow(vLighting.rgb);
 vec2 st=vTextureOffset/max(vTextureInfo.zw,vec2(1.));
 if(surfaceStyle.y>0.){
   float strength=surfaceStyle.y;
   if(emissionMask>0){
     int slot=emissionMask-1;
     vec2 start=vec2(slot%8,slot/8);
     vec4 mask=texture(textures,vec3((start+clamp(fract(st),.002,.998))/8.,0.));
     strength*=max(mask.r,max(mask.g,mask.b))*mask.a;
   }
   fragColor.rgb=mix(fragColor.rgb,max(base,fragColor.rgb),strength);
 }
 float gloss=gearPart==1 ? armorGlint : surfaceStyle.x;
 if(gloss>0.){
   float shimmer=pow(max(0.,sin(dot(st,vec2(18.,24.))+surfaceStyle.w*4.)),5.);
   fragColor.rgb+=vec3(.56,.22,.94)*gloss*(.16+.7*shimmer);
 }
 if(surfaceStyle.z>0.){
   float stage=ceil(surfaceStyle.z*10.)*.1;
   if(fractures(st)<.22*stage && length(fract(st)-.5)<stage*.82)fragColor.rgb*=.12;
 }
}

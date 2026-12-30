uniform mat4 sunVP;
uniform int sunPass;
out vec3 worldPos;
in vec3 aPosition;
in vec4 aTextureInfo;
in ivec3 aTextureOffset;
in vec4 aColor;
in int id;

uniform mat4 perspectiveMatrix;
uniform mat4 cameraMatrix;
uniform mat4 modelMatrix[10];
uniform float lightLevel;
uniform float skyOffset;
uniform vec2 lighting;

flat out int tiled;
flat out int gearPart;
out vec4 vColor;
out vec4 vTextureInfo;
out vec2 vTextureOffset;
out float vAtlas;
out float vID;
out vec3 vLighting;

#include get_light

uniform vec4 vanish[10];
uniform vec3 boxLo[10], boxHi[10];
uniform int pieces;
out vec3 localUV;
flat out vec4 fx;
float noise1(float n){return fract(sin(n*12.9898+78.233)*43758.5453);}
void main() {
	vec3 pos = vec3(aPosition.x, -aPosition.y, aPosition.z);
	fx=vanish[id]; localUV=vec3(0.);
 if(fx.x>0.0){
   vec3 span=max(boxHi[id]-boxLo[id],vec3(.0001));
   localUV=(pos-boxLo[id])/span;
   if(fx.y==3.0) pos=mix(pos,boxLo[id]+span*.5,fx.x);
 }
 if(pieces==1){
   float n=float(gl_InstanceID+1+id*201);
   float age=fx.x-noise1(n)*.80;
   if(fx.y!=5.0||age<0.||age>.20){gl_Position=vec4(3.,3.,3.,1.);return;}
   vec3 extent=boxHi[id]-boxLo[id];
   float d=age*5.;
   vec3 scatter=vec3(noise1(n+3000.),noise1(n+6000.),noise1(n+9000.));
   vec3 center=mix(boxLo[id],boxHi[id],scatter);
   float unit=max(extent.x,max(extent.y,extent.z));
   pos=center+unit*(d*(scatter-vec3(.5,.08,.5))+.046*(1.-d)*(localUV-.5));
   fx=vec4(0.);
 }
 worldPos=(modelMatrix[id]*vec4(pos,1.)).xyz;
 gl_Position = sunPass==1 ? sunVP*vec4(worldPos,1.) : perspectiveMatrix * cameraMatrix * modelMatrix[id] * vec4(pos, 1.0);

	vColor = aColor;
	vTextureInfo = aTextureInfo;
	vTextureOffset = vec2(aTextureOffset.xy) / 16.0;
	vAtlas = 0.0;
    tiled = int(aTextureOffset.z < 0);
    gearPart = int(aTextureOffset.z == -2);
    if (aTextureOffset.z > 0) vColor.rgb *= float(aTextureOffset.z) * 0.001;
	vID = float(id);

	vLighting = getLight(lighting);
}

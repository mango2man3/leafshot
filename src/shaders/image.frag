uniform sampler2D sheet;
uniform float alpha;
in vec2 coord;
in vec3 world;
out vec4 result;
void main(){
 result=texture(sheet,coord);
 if(result.a<.001)discard;
 if(effectID>0)result=applyEffect(result,world,meshPoint,coord,effectTime,0);
 result.a*=alpha;
}

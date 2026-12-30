uniform mat4 vp,card;
out vec3 meshPoint,world;
out vec2 coord;
void main(){
 vec2 corner=vec2(gl_VertexID & 1,gl_VertexID >> 1);
 coord=vec2(corner.x,1.-corner.y);
 meshPoint=vec3(corner-.5,0.);
 world=(card*vec4(meshPoint,1.)).xyz;
 gl_Position=vp*vec4(world,1.);
}

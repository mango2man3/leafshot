#version 330 core
uniform mat4 projection;
uniform vec3 anchor;
uniform vec2 extent;
out vec2 uv;
void main(){
 vec2 corner=vec2(gl_VertexID & 1,gl_VertexID >> 1);
 uv=vec2(corner.x,1.-corner.y);
 gl_Position=projection*vec4(anchor+vec3((corner-vec2(.5,0))*extent,0),1);
}

attribute vec3 a_position;
attribute vec3 a_normal;
attribute vec2 a_uv;
attribute vec3 a_colour;

uniform mat4 u_camera;
uniform mat4 u_model;
uniform vec2 u_resolution;
uniform float u_lit;

varying vec3 v_uv_affine;
varying vec3 v_colour;
varying float v_fog;

const vec3 LIGHT_DIRECTION = vec3(0.35, 0.5, 0.8);
const float AMBIENT = 0.35;
const float FOG_START = 4.4;
const float FOG_END = 9.0;
const float THICKEST_FOG = 0.85;

vec4 snap_to_pixels(vec4 position) {
    vec2 half_resolution = u_resolution * 0.5;
    vec2 pixel = floor(position.xy / position.w * half_resolution + 0.5);
    return vec4(pixel / half_resolution * position.w, position.zw);
}

void main() {
    vec3 normal = normalize((u_model * vec4(a_normal, 0.0)).xyz);
    float diffuse = max(dot(normal, normalize(LIGHT_DIRECTION)), 0.0);

    gl_Position = snap_to_pixels(u_camera * u_model * vec4(a_position, 1.0));
    v_uv_affine = vec3(a_uv, 1.0) * gl_Position.w;
    v_colour = a_colour * mix(1.0, AMBIENT + diffuse, u_lit);
    v_fog = clamp((gl_Position.w - FOG_START) / (FOG_END - FOG_START), 0.0, THICKEST_FOG) * u_lit;
}

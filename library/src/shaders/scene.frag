uniform sampler2D u_texture;
uniform vec3 u_fog_colour;
uniform float u_visibility;

varying vec3 v_uv_affine;
varying vec3 v_colour;
varying float v_fog;

const float COLOUR_STEPS = 31.0;

float bayer2(vec2 cell) {
    cell = floor(cell);
    return fract(cell.x / 2.0 + cell.y * cell.y * 0.75);
}

float bayer4(vec2 cell) {
    return bayer2(cell * 0.5) * 0.25 + bayer2(cell);
}

void main() {
    vec4 texel = texture2D(u_texture, v_uv_affine.xy / v_uv_affine.z);
    float threshold = bayer4(mod(gl_FragCoord.xy, 4.0));
    if (texel.a < 0.5 || u_visibility <= threshold) {
        discard;
    }
    vec3 colour = mix(min(texel.rgb * v_colour, 1.0), u_fog_colour, v_fog);
    gl_FragColor = vec4(floor(colour * COLOUR_STEPS + threshold) / COLOUR_STEPS, 1.0);
}

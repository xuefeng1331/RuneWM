#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

// the texture, the picture in it, and where the wave starts, in pixels
uniform vec2 full;
uniform vec2 size;
uniform vec2 origin;
// 0 is nothing, 1 is the picture
uniform float amount;
uniform float time;
uniform float runes;
uniform vec3 ink;
//_CLIP_

const vec2 CELL = vec2(10.0, 20.0);
const float SHADES = 10.0;

float roll(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec4 at(vec2 px) {
    return texture2D(tex, clamp(px, vec2(0.5), size - 0.5) / full);
}

// one letter out of the row below the picture
float letter(float which, vec2 inside) {
    return texture2D(tex, vec2(which * CELL.x + inside.x, size.y + inside.y) / full).a;
}

void main() {
    vec2 px = v_coords * full;
    vec2 cell = floor(px / CELL);
    vec2 inside = px - cell * CELL;
    vec2 middle = (cell + 0.5) * CELL;

    // a wave from the origin to the furthest corner, ragged at the front
    float reach = length(max(origin, size - origin));
    float turn = length(middle - origin) / max(reach, 1.0) * 0.5 + roll(cell) * 0.16;
    float step_ = (amount - turn) / 0.34;

    vec4 color = texture2D(tex, v_coords);
    if (step_ <= 0.0) {
        color = vec4(0.0);
    } else if (step_ < 1.0) {
        vec4 near_ = (at(middle + vec2(-2.5, -5.0)) + at(middle + vec2(2.5, -5.0)) + at(middle + vec2(-2.5, 5.0)) + at(middle + vec2(2.5, 5.0))) * 0.25;
        float bright = dot(near_.rgb, vec3(0.3, 0.59, 0.11));
        float dice = roll(cell + floor(time * 22.0) * 7.0);
        // runes first, then the picture itself in letters, light ones for light places
        float which = step_ < 0.55
            ? SHADES + floor(dice * runes)
            : floor(clamp(sqrt(bright) * 0.95 + (dice - 0.5) * 0.12, 0.0, 0.999) * SHADES);
        float mask = letter(which, inside);
        // the front of the wave glows
        vec3 glow = mix(vec3(1.0), ink, smoothstep(0.0, 0.22, step_));
        vec3 front = mix(glow, near_.rgb * 1.25 + 0.08, smoothstep(0.35, 0.7, step_) * step(0.12, bright));
        float solid = smoothstep(0.0, 0.3, step_) * near_.a;
        vec4 back = vec4(near_.rgb * 0.45, near_.a) * solid;
        vec4 written = mix(back, vec4(min(front, vec3(1.0)), 1.0) * near_.a, mask * (0.35 + 0.65 * smoothstep(0.0, 0.1, step_)));
        color = mix(written, color, smoothstep(0.78, 1.0, step_));
    }
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    color *= alpha * clipped();
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}

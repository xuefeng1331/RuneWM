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

// the texture, and the picture in it, in pixels
uniform vec2 full;
uniform vec2 size;
// 0 is nothing, 1 is the picture
uniform float amount;
uniform float time;
// 0 is letters, 1 is unrolling, 2 is a bad line
uniform float effect;
// see Course and Pattern
uniform float course;
uniform vec2 way;
uniform float pattern;
// how torn the front is, and how long the letters stay behind it
uniform float ragged;
uniform float trail;
// how big the letters are, and how often they change
uniform float zoom;
uniform float shuffle;
uniform float runes;
uniform vec3 ink;
uniform vec3 ink2;
//_CLIP_

const vec2 LETTER = vec2(10.0, 20.0);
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
    return texture2D(tex, vec2(which * LETTER.x + inside.x, size.y + inside.y) / full).a;
}

// how far a place is along the way, 0 to 1
float along(vec2 px) {
    vec2 q = px / size - 0.5;
    if (course < 0.5) return length(px - way) / max(length(max(abs(way), abs(size - way))), 1.0);
    if (course < 1.5) return dot(q, way) + 0.5;
    if (course < 2.5) return 1.0 - 2.0 * max(abs(q.x), abs(q.y));
    float off = 2.0 * abs(dot(q, way));
    return course < 3.5 ? off : 1.0 - off;
}

// the lane a cell is in, side by side with others that go the same way
float lane(vec2 cell, vec2 px) {
    if (course > 0.5 && course < 1.5) return abs(way.y) > abs(way.x) ? cell.x : abs(way.x) > abs(way.y) ? cell.y : cell.x - cell.y;
    if (course > 2.5) return cell.y;
    vec2 from = px - (course < 0.5 ? way : size * 0.5);
    return floor(atan(from.y, from.x) * 24.0);
}

vec4 written(vec2 px) {
    vec2 big = LETTER * zoom;
    vec2 cell = floor(px / big);
    vec2 inside = (px - cell * big) / zoom;
    vec2 middle = min((cell + 0.5) * big, size);

    float far = clamp(along(middle), 0.0, 1.0);
    float rest = max(1.0 - trail - ragged, 0.0);
    float turn;
    if (pattern < 0.5) turn = far * rest + roll(cell) * ragged;
    // every lane sets off at its own time
    else if (pattern < 1.5) turn = far * rest * 0.6 + roll(vec2(lane(cell, middle), 3.0)) * (rest * 0.4 + ragged * 0.8) + roll(cell) * ragged * 0.2;
    else if (pattern < 2.5) turn = fract(far * 4.999) * rest + roll(cell) * ragged;
    else if (pattern < 3.5) {
        vec2 from = middle - (course < 0.5 ? way : size * 0.5);
        turn = fract(atan(from.y, from.x) / 6.2832 + 0.25 + far) * rest * 0.7 + far * rest * 0.3 + roll(cell) * ragged;
    }
    else if (pattern < 4.5) {
        vec2 block = floor(cell / vec2(6.0, 3.0));
        turn = (far * 0.5 + mod(block.x + block.y, 2.0) * 0.5) * rest + roll(cell) * ragged;
    }
    else turn = roll(cell) * (rest + ragged);
    float step_ = (amount - turn) / trail;

    if (step_ <= 0.0) return vec4(0.0);
    vec4 color = at(px);
    if (step_ >= 1.0) return color;
    vec2 near = big * 0.25;
    vec4 near_ = (at(middle - near) + at(middle + vec2(near.x, -near.y)) + at(middle + vec2(-near.x, near.y)) + at(middle + near)) * 0.25;
    float bright = dot(near_.rgb, vec3(0.3, 0.59, 0.11));
    float dice = roll(cell + floor(time * shuffle) * 7.0);
    // runes first, then the picture itself in letters, light ones for light places
    float which = step_ < 0.55
        ? SHADES + floor(dice * runes)
        : floor(clamp(sqrt(bright) * 0.95 + (dice - 0.5) * 0.12, 0.0, 0.999) * SHADES);
    float mask = letter(which, inside);
    // the front of the wave glows
    vec3 glow = mix(vec3(1.0), mix(ink, ink2, far), smoothstep(0.0, 0.22, step_));
    vec3 front = mix(glow, near_.rgb * 1.25 + 0.08, smoothstep(0.35, 0.7, step_) * step(0.12, bright));
    float solid = smoothstep(0.0, 0.3, step_) * near_.a;
    vec4 back = vec4(near_.rgb * 0.45, near_.a) * solid;
    vec4 text = mix(back, vec4(min(front, vec3(1.0)), 1.0) * near_.a, mask * (0.35 + 0.65 * smoothstep(0.0, 0.1, step_)));
    return mix(text, color, smoothstep(0.78, 1.0, step_));
}

// like a scroll: what is still rolled up lies on what is already flat
vec4 unrolled(vec2 px) {
    float open = 1.0 - pow(1.0 - amount, 3.0);
    float far = along(px);
    float thick = 26.0 / max(size.x, size.y) * (1.0 - smoothstep(0.9, 1.0, open));
    float front = open * (1.0 + thick);
    if (far > front) return vec4(0.0);
    vec4 color = at(px);
    float on = (front - far) / max(thick, 0.0001);
    if (on >= 1.0) return color;
    // the roll shows its back, darker towards its edges, with a line of light at the front
    vec4 back = course > 0.5 && course < 1.5 ? at(px + way * size * (front - far) * 2.0) : color;
    float light = 0.35 + 0.5 * sin(on * 3.1416);
    vec3 edge = mix(ink, ink2, open);
    return vec4(mix(back.rgb * light, edge, 1.0 - smoothstep(0.0, 0.18, on)), 1.0) * color.a;
}

// a picture on a bad line that gets better
vec4 torn(vec2 px) {
    float bad = pow(1.0 - amount, 1.6);
    float tick = floor(time * 24.0);
    vec2 cell = floor(px / LETTER);
    float row = floor(cell.y / (1.0 + floor(roll(vec2(tick, 1.0)) * 3.0)));
    float dice = roll(vec2(row, tick));
    float off = floor((roll(vec2(row, tick + 31.0)) - 0.5) * 2.0 * bad * 14.0) * LETTER.x * step(1.0 - bad, dice + 0.25);
    if (roll(vec2(row + 90.0, floor(time * 12.0))) < bad * 1.3 - 0.35) return vec4(0.0);
    vec2 from = px + vec2(off, 0.0);
    float inside_ = step(0.0, from.x) * step(from.x, size.x);
    vec4 color = at(from);
    float split = bad * 7.0;
    color.r = at(from + vec2(split, 0.0)).r;
    color.b = at(from - vec2(split, 0.0)).b;
    if (roll(cell + tick) < bad * 0.4) {
        float mask = letter(SHADES + floor(roll(cell + tick * 3.0) * runes), px - cell * LETTER);
        color.rgb = mix(color.rgb * 0.4, mix(ink, ink2, dice) * color.a, mask);
    }
    return color * inside_ * smoothstep(0.0, 0.12, amount);
}

void main() {
    vec2 px = v_coords * full;
    vec4 color = effect < 0.5 ? written(px) : effect < 1.5 ? unrolled(px) : torn(px);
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

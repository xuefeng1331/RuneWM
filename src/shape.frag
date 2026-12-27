// one shape: a filled box, the line around it, or its shadow

precision highp float;

varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

// real pixels for each of ours
uniform float zoom;
// left, top, width, height
uniform vec4 box;
uniform float radius;
// of the line; 0 fills the box
uniform float width;
// two thin lines instead of one
uniform float split;
// how far a shadow reaches; 0 is no shadow. It is not drawn under the window itself.
uniform float soft;
uniform vec4 hole;
uniform vec4 c0;
uniform vec4 c1;
uniform vec4 c2;
uniform vec4 c3;
uniform float count;
// the way the colours go
uniform vec2 turn;
// how far the light has run around, and the colour before it came
uniform float lit;
uniform vec4 rest;
uniform float start;

float edge(vec2 at, vec4 r, float corner) {
    vec2 mid = r.zw * 0.5;
    corner = min(corner, min(mid.x, mid.y));
    vec2 q = abs(at - r.xy - mid) - mid + corner;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - corner;
}

float inside(float far) {
    return clamp(0.5 - far * zoom, 0.0, 1.0);
}

vec4 blend(vec2 at) {
    float along = dot(at - box.xy - box.zw * 0.5, turn) / max(dot(box.zw, abs(turn)), 1.0) + 0.5;
    float step_ = clamp(along, 0.0, 1.0) * (count - 1.0);
    vec4 c = mix(c0, c1, clamp(step_, 0.0, 1.0));
    c = mix(c, c2, clamp(step_ - 1.0, 0.0, 1.0));
    return mix(c, c3, clamp(step_ - 2.0, 0.0, 1.0));
}

// light runs both ways around from the title
vec4 run(vec2 at, vec4 own) {
    vec2 p = at - box.xy;
    float w = box.z;
    float h = box.w;
    float nearest = min(min(p.y, h - p.y), min(p.x, w - p.x));
    float way;
    if (nearest == p.y) way = abs(p.x - start);
    else if (nearest == p.x) way = start + p.y;
    else if (nearest == w - p.x) way = min(w - start + p.y, start + 2.0 * h + w - p.y);
    else way = min(start + h + p.x, w - start + h + w - p.x);
    way /= w + h;
    float front = lit * 1.15;
    if (way > front) return rest;
    return mix(own, vec4(1.0), max(1.0 - (front - way) / 0.14, 0.0) * 0.85);
}

void main() {
    vec2 at = v_coords * size;
    float far = edge(at, box, radius);
    float cover;
    if (soft > 0.0) {
        float near_ = clamp(1.0 - far / soft, 0.0, 1.0);
        cover = near_ * near_ * (1.0 - inside(edge(at, hole, radius)));
    } else {
        cover = inside(far);
        if (width > 0.0) cover -= inside(far + width);
        if (split > 0.0) cover -= inside(far + 2.0) - inside(far + 4.0);
    }
    vec4 c = blend(at);
    if (lit < 1.0) c = run(at, c);
    gl_FragColor = vec4(c.rgb, 1.0) * c.a * clamp(cover, 0.0, 1.0) * alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0) gl_FragColor = vec4(0.0, 0.2, 0.0, 0.2) + gl_FragColor * 0.8;
#endif
}

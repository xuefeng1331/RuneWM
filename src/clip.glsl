// what lies outside of a box with round corners isn't drawn
uniform vec4 clip_box;
uniform float clip_radius;
// from a pixel of the target to a place on it
uniform vec4 clip_turn;
uniform vec2 clip_move;

float clipped() {
    if (clip_radius <= 0.0) return 1.0;
    vec2 at = mat2(clip_turn.xy, clip_turn.zw) * gl_FragCoord.xy + clip_move;
    vec2 mid = clip_box.zw * 0.5;
    float corner = min(clip_radius, min(mid.x, mid.y));
    vec2 q = abs(at - clip_box.xy - mid) - mid + corner;
    float far = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - corner;
    return clamp(0.5 - far, 0.0, 1.0);
}

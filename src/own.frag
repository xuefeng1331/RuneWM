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

// the texture, the picture in it, and seconds that start again every minute
uniform vec2 full;
uniform vec2 size;
uniform float time;
// 0 is gone, 1 is there
uniform float amount;
uniform float closing;
uniform vec3 accent;
//_CLIP_

// the picture at a place, in pixels; nothing around it
vec4 pic(vec2 at) {
    vec2 in_ = step(vec2(0.0), at) * step(at, size);
    return texture2D(tex, clamp(at, vec2(0.5), size - 0.5) / full) * in_.x * in_.y;
}

#line 1
//_OWN_

void main() {
    vec4 color = own(v_coords * full, size, amount) * alpha * clipped();
#if defined(DEBUG_FLAGS)
    if (tint == 1.0) color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}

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

// how big the picture is, how far apart the samples are, and what is mixed in
uniform vec2 full;
uniform vec2 step_;
uniform vec4 stain;
//_CLIP_

vec3 at(float n) {
    return texture2D(tex, clamp(v_coords + step_ * n / full, 0.5 / full, 1.0 - 0.5 / full)).rgb;
}

void main() {
    vec3 sum = at(0.0) * 0.196 + (at(-1.0) + at(1.0)) * 0.175 + (at(-2.0) + at(2.0)) * 0.121
        + (at(-3.0) + at(3.0)) * 0.066 + (at(-4.0) + at(4.0)) * 0.040;
    vec4 color = vec4(mix(sum, stain.rgb, stain.a), 1.0) * alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0) color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}

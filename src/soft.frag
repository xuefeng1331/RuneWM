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

// how big the texture is, in pixels
uniform vec2 full;

//_CLIP_

void main() {
    // the picture is a small one already; spread over its neighbors its pixels can't be told apart
    vec2 pixel = 1.4 / full;
    vec4 color = vec4(0.0);
    for (int x = -1; x <= 1; x++) {
        for (int y = -1; y <= 1; y++) {
            float weight = (2.0 - abs(float(x))) * (2.0 - abs(float(y))) / 16.0;
            color += texture2D(tex, clamp(v_coords + vec2(float(x), float(y)) * pixel, 0.5 / full, 1.0 - 0.5 / full)) * weight;
        }
    }
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    color *= alpha * clipped();
#if defined(DEBUG_FLAGS)
    if (tint == 1.0) color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}

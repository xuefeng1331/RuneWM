[RuneWM](../README.md) › [Wiki](README.md) › **Shaders**

# Shaders

A shader is a small program that runs on the graphics card, once for every pixel. RuneWM lets you bring your own for two things: how windows appear and disappear, and the whole screen.

You need to know a bit of GLSL for this page, or copy the ones here and change numbers until something nice happens. That's how most people learn it.

## How it works

Write a file with one function in it:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    return pic(at);
}
```

It's asked for the color of the pixel `at`. This one says: the one that belongs there. So nothing changes.

| You get | |
| --- | --- |
| `at` | where the pixel is, in pixels, from the top left |
| `size` | how big the window or the screen is |
| `t` | how much of the window is there: 0 is gone, 1 is all there. For the screen it's always 1 |
| `pic(place)` | the color of the picture at another place. Outside of it, nothing |
| `time` | seconds. It starts again every minute, so make things that repeat fit into 60 |
| `closing` | 1 while the window closes, 0 while it opens |
| `accent` | the accent color of your theme |

It's GLSL ES 1.00: `for` loops need fixed numbers, and there is no `texture()`, only `pic()`.

**Colors are multiplied by their alpha.** To make something half see-through, multiply all four numbers: `return c * 0.5;`.

## Windows

```
effect_shader = burn.frag
open = own
close = own
```

The file is looked for next to the config, in `~/.config/runewm/`. Or give the whole path.

**Burn**: it catches fire at the edges of a noise:

```glsl
float rnd(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(rnd(i), rnd(i + vec2(1.0, 0.0)), f.x), mix(rnd(i + vec2(0.0, 1.0)), rnd(i + vec2(1.0, 1.0)), f.x), f.y);
}
vec4 own(vec2 at, vec2 size, float t) {
    float n = noise(at / 40.0) * 0.7 + noise(at / 9.0) * 0.3;
    float edge = t * 1.2 - n;
    vec4 c = pic(at) * step(0.0, edge);
    float glow = smoothstep(0.12, 0.0, edge) * step(0.0, edge) * step(t, 0.999);
    return c + vec4(1.0, 0.45, 0.1, 0.0) * glow * c.a;
}
```

**Old television**: it folds into a line, then into a point:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    vec2 mid = size * 0.5;
    float high = clamp(t * 2.0 - 0.6, 0.01, 1.0);
    float wide = clamp(t * 2.0, 0.01, 1.0);
    vec4 c = pic(mid + (at - mid) / vec2(wide, high));
    return c + vec4(c.a) * (1.0 - high) * 0.8;
}
```

**Slices**: strips that come in from both sides:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    float strip = floor(at.y / 24.0);
    float way = mod(strip, 2.0) * 2.0 - 1.0;
    float late = clamp(t * 1.6 - strip * 24.0 / size.y * 0.6, 0.0, 1.0);
    return pic(vec2(at.x + way * (1.0 - late) * size.x, at.y)) * late;
}
```

## The whole screen

```
screen_shader = crt.frag
```

**Old monitor**:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    vec2 p = at / size * 2.0 - 1.0;
    p *= 1.0 + 0.018 * dot(p.yx, p.yx);
    vec2 q = (p * 0.5 + 0.5) * size;
    vec3 c = pic(q).rgb;
    c *= 0.86 + 0.14 * sin(q.y * 3.14159 * 0.5);
    c *= 1.0 - 0.14 * dot(p, p);
    return vec4(c, 1.0);
}
```

**No colors**, for concentrating:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    float light = dot(pic(at).rgb, vec3(0.2126, 0.7152, 0.0722));
    return vec4(vec3(light), 1.0);
}
```

**Film grain**, which moves:

```glsl
vec4 own(vec2 at, vec2 size, float t) {
    float grain = fract(sin(dot(at + floor(time * 24.0), vec2(12.9898, 78.233))) * 43758.5453);
    return vec4(pic(at).rgb * (0.94 + 0.12 * grain), 1.0);
}
```

A few things to know:

- Your eyes see it, but **screenshots and recordings don't**. They show the desktop without it.
- The mouse still clicks where the pixel really is, so don't bend the screen too much.
- A shader that uses `time` draws the whole screen about 30 times a second, all the time. One without it only draws when something changes. On a laptop you'll notice the difference.
- A shortcut to turn it off is a good idea: `bind = super+f12 = set screen_shader`

## When it's wrong

RuneWM reads the file again when you save it. If there's a mistake in it, a message tells you, the usual effect is used, and the log has the exact line:

```sh
tail ~/.local/state/runewm/log
```

Line numbers are those of your file. The three classics: `1` where it has to be `1.0`, a missing `;`, and dividing by zero.

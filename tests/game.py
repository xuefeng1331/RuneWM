"""A tiny SDL game: grabs the mouse, says what it gets. Arguments: title, then any of lock, full, warp."""

import ctypes
import sys
import time

sdl = ctypes.CDLL("libSDL2-2.0.so.0")
sdl.SDL_CreateWindow.restype = sdl.SDL_CreateRenderer.restype = ctypes.c_void_p
sdl.SDL_CreateWindow.argtypes = [ctypes.c_char_p] + [ctypes.c_int] * 4 + [ctypes.c_uint32]
sdl.SDL_GetError.restype = ctypes.c_char_p
title, flags = sys.argv[1], sys.argv[2:]


def say(*what):
    print(title, *what, flush=True)


assert sdl.SDL_Init(0x20) == 0, sdl.SDL_GetError()
SHOWN, RESIZABLE, DESKTOP, REAL = 4, 32, 0x1001, 1
win = ctypes.c_void_p(sdl.SDL_CreateWindow(title.encode(), 0, 0, 640, 480, SHOWN | RESIZABLE | (DESKTOP if "full" in flags else 0)))
ren = ctypes.c_void_p(sdl.SDL_CreateRenderer(win, -1, 0))
if "lock" in flags:
    say("lock", sdl.SDL_SetRelativeMouseMode(1))
event = (ctypes.c_uint8 * 64)()
start, size = time.time(), None
while time.time() - start < 40:
    while sdl.SDL_PollEvent(event):
        kind = int.from_bytes(event[:4], "little")
        ints = [int.from_bytes(event[i:i + 4], "little", signed=True) for i in range(0, 56, 4)]
        if kind == 0x100:
            say("quit")
            sys.exit()
        elif kind == 0x300:
            say("key", ints[4])
            if ints[4] == 20 and "lock" in flags:  # q
                say("unlock", sdl.SDL_SetRelativeMouseMode(0))
        elif kind == 0x400:
            say("moved", ints[7], ints[8]) if "lock" in flags else say("at", ints[5], ints[6])
        elif kind == 0x401:
            say("button", event[16], "at", ints[5], ints[6])
        elif kind == 0x200 and event[12] in (12, 13):
            say("focus", int(event[12] == 12))
    w, h = ctypes.c_int(), ctypes.c_int()
    sdl.SDL_GetWindowSize(win, ctypes.byref(w), ctypes.byref(h))
    if (w.value, h.value) != size:
        size = w.value, h.value
        say("size", *size)
    sdl.SDL_SetRenderDrawColor(ren, 0, 200, 0, 255)
    sdl.SDL_RenderClear(ren)
    sdl.SDL_RenderPresent(ren)
    time.sleep(.01)

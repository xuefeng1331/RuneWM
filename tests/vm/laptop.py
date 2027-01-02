"""Runs inside the virtual PC: a touchpad and a lid made of nothing. Does what the lines in /run/laptop-do say."""
import os, time

from evdev import AbsInfo, UInput, ecodes as e

W, H, UNIT = 4000, 2400, 40  # 10 x 6 cm
axis = lambda most, unit=0: AbsInfo(0, 0, most, 0, 0, unit)
TOOLS = [e.BTN_TOOL_FINGER, e.BTN_TOOL_DOUBLETAP, e.BTN_TOOL_TRIPLETAP, e.BTN_TOOL_QUADTAP]
pad = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_TOUCH, *TOOLS],
              e.EV_ABS: [(e.ABS_X, axis(W, UNIT)), (e.ABS_Y, axis(H, UNIT)), (e.ABS_MT_SLOT, axis(4)), (e.ABS_MT_TRACKING_ID, axis(65535)),
                         (e.ABS_MT_POSITION_X, axis(W, UNIT)), (e.ABS_MT_POSITION_Y, axis(H, UNIT))]},
             name="Runes Touchpad", bustype=e.BUS_I2C, input_props=[e.INPUT_PROP_POINTER, e.INPUT_PROP_BUTTONPAD])
lid = UInput({e.EV_SW: [e.SW_LID]}, name="Lid Switch", bustype=e.BUS_HOST)
count = 0


def put(spots):
    """fingers on the pad, each at its spot"""
    for slot, (x, y) in enumerate(spots):
        pad.write(e.EV_ABS, e.ABS_MT_SLOT, slot)
        pad.write(e.EV_ABS, e.ABS_MT_POSITION_X, int(x)), pad.write(e.EV_ABS, e.ABS_MT_POSITION_Y, int(y))
    pad.write(e.EV_ABS, e.ABS_X, int(spots[0][0])), pad.write(e.EV_ABS, e.ABS_Y, int(spots[0][1]))


def touch(fingers, dx=0, dy=0, steps=25):
    """`fingers` beside each other go that many millimetres, and up again"""
    global count
    spots = [(W / 2 - dx * UNIT / 2 + i * 600 - 300 * fingers, H / 2 - dy * UNIT / 2) for i in range(fingers)]
    for slot in range(fingers):
        count += 1
        pad.write(e.EV_ABS, e.ABS_MT_SLOT, slot), pad.write(e.EV_ABS, e.ABS_MT_TRACKING_ID, count)
    put(spots)
    pad.write(e.EV_KEY, e.BTN_TOUCH, 1), pad.write(e.EV_KEY, TOOLS[fingers - 1], 1), pad.syn()
    time.sleep(.03)
    for step in range(1, steps + 1) if dx or dy else ():
        put([(x + dx * UNIT * step / steps, y + dy * UNIT * step / steps) for x, y in spots]), pad.syn()
        time.sleep(.012)
    for slot in range(fingers):
        pad.write(e.EV_ABS, e.ABS_MT_SLOT, slot), pad.write(e.EV_ABS, e.ABS_MT_TRACKING_ID, -1)
    pad.write(e.EV_KEY, e.BTN_TOUCH, 0), pad.write(e.EV_KEY, TOOLS[fingers - 1], 0), pad.syn()


os.mkfifo("/run/laptop-do")
while True:
    for line in open("/run/laptop-do"):
        what, *numbers = line.split()
        numbers = [int(n) for n in numbers]
        if what == "lid":
            lid.write(e.EV_SW, e.SW_LID, numbers[0]), lid.syn()
        else:
            touch(*numbers)

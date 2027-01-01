/* A game for Wine with the kinds of pop-ups real ones have. Every window is a color, so a test can tell them apart.
 * It does what it reads: "shade 153", "page", "toast", "hide NAME", "move", and says where its windows are and what is clicked. */
#include <windows.h>
#include <stdio.h>
#include <string.h>

static HWND game, shown[4];
static const char *names[4] = {"shade", "page", "toast", "hole"};
static int wide, high;

static void say(const char *name, const char *what, HWND w)
{
    RECT r;
    GetWindowRect(w, &r);
    printf("%s %s %ld %ld %ld %ld\n", name, what, r.left, r.top, r.right - r.left, r.bottom - r.top);
    fflush(stdout);
}

static const char *name_of(HWND w)
{
    for (int i = 0; i < 4; i++) if (shown[i] == w) return names[i];
    return "game";
}

static LRESULT CALLBACK proc(HWND w, UINT msg, WPARAM wp, LPARAM lp)
{
    switch (msg) {
    case WM_LBUTTONDOWN: say(name_of(w), "pressed", w); return 0;
    case WM_ACTIVATE: say(name_of(w), LOWORD(wp) ? "active" : "idle", w); break;
    case WM_SIZE: if (w == game) { wide = LOWORD(lp); high = HIWORD(lp); say("game", "size", w); } break;
    case WM_KEYDOWN: printf("%s key %d\n", name_of(w), (int)wp); fflush(stdout); return 0;
    case WM_DESTROY: if (w == game) PostQuitMessage(0); return 0;
    }
    return DefWindowProcA(w, msg, wp, lp);
}

static HWND window(const char *class, COLORREF colour, const char *title, DWORD ex, RECT r, HWND owner)
{
    WNDCLASSA c = {0};
    c.lpfnWndProc = proc; c.hInstance = GetModuleHandleA(NULL); c.lpszClassName = class;
    c.hbrBackground = CreateSolidBrush(colour); c.hCursor = LoadCursorA(NULL, (const char *)IDC_ARROW);
    RegisterClassA(&c);
    return CreateWindowExA(ex, class, title, WS_POPUP, r.left, r.top, r.right, r.bottom, owner, NULL, c.hInstance, NULL);
}

/* a page with a see-through edge, drawn pixel by pixel: a blue box in the middle of nothing */
static void page(HWND w)
{
    BITMAPINFO info = {{sizeof(BITMAPINFOHEADER), wide, -high, 1, 32, BI_RGB}};
    DWORD *bits;
    HDC dc = CreateCompatibleDC(NULL);
    HBITMAP map = CreateDIBSection(dc, &info, DIB_RGB_COLORS, (void **)&bits, NULL, 0);
    for (int y = 0; y < high; y++) for (int x = 0; x < wide; x++)
        bits[y * wide + x] = (x > wide / 4 && x < wide * 3 / 4 && y > high / 4 && y < high * 3 / 4) ? 0xff0000ff : 0;
    SelectObject(dc, map);
    SIZE size = {wide, high};
    POINT from = {0, 0};
    BLENDFUNCTION blend = {AC_SRC_OVER, 0, 255, AC_SRC_ALPHA};
    UpdateLayeredWindow(w, NULL, NULL, &size, dc, &from, 0, &blend, ULW_ALPHA);
    DeleteDC(dc); DeleteObject(map);
}

/* green and white stripes: a picture out of focus is easy to tell from a sharp one */
static void stripes(void)
{
    HDC dc = GetDC(game);
    HBRUSH white = CreateSolidBrush(0xffffff), green = CreateSolidBrush(0x00c800);
    for (int x = 0; x < wide; x += 8) { RECT r = {x, 0, x + 8, high}; FillRect(dc, &r, x / 8 % 2 ? white : green); }
    ReleaseDC(game, dc); DeleteObject(white); DeleteObject(green);
}

static void command(char *line)
{
    POINT at = {0, 0};
    int i, n = 0;
    ClientToScreen(game, &at);
    if (sscanf(line, "shade %d", &n) == 1) {
        RECT r = {at.x, at.y, wide, high};
        shown[0] = window("shade", 0, "", WS_EX_LAYERED, r, game);
        SetLayeredWindowAttributes(shown[0], 0, n, LWA_ALPHA);
        ShowWindow(shown[0], SW_SHOW);
    } else if (!strcmp(line, "page")) {
        RECT r = {at.x, at.y, wide, high};
        shown[1] = window("page", 0, "WebPage", WS_EX_LAYERED, r, game);
        page(shown[1]);
        ShowWindow(shown[1], SW_SHOW);
    } else if (!strcmp(line, "hole")) {
        /* all that is red isn't there: what is left is a blue box again */
        RECT r = {at.x, at.y, wide, high}, box = {wide / 4, high / 4, wide * 3 / 4, high * 3 / 4};
        shown[3] = window("hole", 0x0000ff, "KeyColor", WS_EX_LAYERED, r, game);
        SetLayeredWindowAttributes(shown[3], 0x0000ff, 255, LWA_COLORKEY);
        ShowWindow(shown[3], SW_SHOW);
        UpdateWindow(shown[3]);
        HDC dc = GetDC(shown[3]);
        HBRUSH blue = CreateSolidBrush(0xff0000);
        FillRect(dc, &box, blue);
        ReleaseDC(shown[3], dc); DeleteObject(blue);
    } else if (!strcmp(line, "toast")) {
        RECT r = {at.x + 100, at.y + 50, 270, 76};
        shown[2] = window("toast", 0x0000ff, "", WS_EX_LAYERED | WS_EX_NOACTIVATE, r, game);
        SetLayeredWindowAttributes(shown[2], 0, 255, LWA_ALPHA);
        ShowWindow(shown[2], SW_SHOWNOACTIVATE);
    } else if (!strcmp(line, "move")) {
        SetWindowPos(shown[2], NULL, at.x + 300, at.y + 200, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    } else if (!strncmp(line, "hide ", 5)) {
        for (i = 0; i < 4; i++) if (!strcmp(line + 5, names[i])) { DestroyWindow(shown[i]); shown[i] = NULL; }
        stripes();
        return;
    }
    for (i = 0; i < 4; i++) if (shown[i]) say(names[i], "at", shown[i]);
}

static DWORD WINAPI reader(void *thread)
{
    char line[100];
    while (fgets(line, sizeof line, stdin)) {
        line[strcspn(line, "\r\n")] = 0;
        PostMessageA(game, WM_APP, 0, (LPARAM)strdup(line));
    }
    return 0;
}

int main(int argc, char **argv)
{
    MSG msg;
    RECT r = {0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)};
    if (argc > 1) { r.right = 1000; r.bottom = 600; }
    game = window("game", 0x00c800, "Some Game", 0, r, NULL);
    wide = r.right; high = r.bottom;
    ShowWindow(game, SW_SHOW);
    say("game", "size", game);
    CreateThread(NULL, 0, reader, NULL, 0, NULL);
    SetTimer(game, 1, 50, NULL);
    while (GetMessageA(&msg, NULL, 0, 0)) {
        if (msg.message == WM_APP) { command((char *)msg.lParam); free((void *)msg.lParam); continue; }
        if (msg.message == WM_TIMER && msg.hwnd == game) { stripes(); continue; }
        DispatchMessageA(&msg);
    }
    return 0;
}

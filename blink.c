#include <stdint.h>
#include <stdbool.h>

/* === NeuroAster Graphics & Window Runtime (Raylib-compatible / Portable Host) === */
#if !defined(ASTER_BARE_METAL)
#include <stdio.h>
#if defined(__has_include)
#if __has_include(<raylib.h>)
#define ASTER_HAS_RAYLIB 1
#include <raylib.h>
#endif
#endif

static int g_aster_gfx_open = 0;
static int g_aster_gfx_frame = 0;
static int g_aster_gfx_max_frames = 5;
static int g_aster_gfx_w = 800;
static int g_aster_gfx_h = 600;

static int aster_gfx_init_window(int w, int h, const char* title) {
    g_aster_gfx_w = w > 0 ? w : 800;
    g_aster_gfx_h = h > 0 ? h : 600;
    g_aster_gfx_open = 1;
    g_aster_gfx_frame = 0;
#if defined(ASTER_HAS_RAYLIB)
    InitWindow(g_aster_gfx_w, g_aster_gfx_h, title ? title : "NeuroAster App");
    SetTargetFPS(60);
#else
    printf("[NeuroAster GFX] Window '%s' initialized (%dx%d)\n",
           title ? title : "NeuroAster App", g_aster_gfx_w, g_aster_gfx_h);
#endif
    return 1;
}

static int aster_gfx_should_close(void) {
#if defined(ASTER_HAS_RAYLIB)
    return WindowShouldClose() ? 1 : 0;
#else
    if (!g_aster_gfx_open) return 1;
    if (g_aster_gfx_frame >= g_aster_gfx_max_frames) return 1;
    return 0;
#endif
}

static int aster_gfx_begin_drawing(void) {
#if defined(ASTER_HAS_RAYLIB)
    BeginDrawing();
#else
    g_aster_gfx_frame++;
#endif
    return g_aster_gfx_frame;
}

static int aster_gfx_end_drawing(void) {
#if defined(ASTER_HAS_RAYLIB)
    EndDrawing();
#endif
    return 0;
}

static int aster_gfx_clear_bg(int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    ClearBackground(c);
#else
    (void)r; (void)g; (void)b;
#endif
    return 0;
}

static int aster_gfx_draw_rect(int x, int y, int w, int h, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawRectangle(x, y, w, h, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Rect] (%d,%d) %dx%d rgb(%d,%d,%d)\n", x, y, w, h, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_circle(int cx, int cy, int radius, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawCircle(cx, cy, (float)radius, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Circle] center=(%d,%d) r=%d rgb(%d,%d,%d)\n", cx, cy, radius, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_text(const char* text, int x, int y, int font_size, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawText(text ? text : "", x, y, font_size > 0 ? font_size : 20, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Text] '%s' at (%d,%d) size=%d rgb(%d,%d,%d)\n", text ? text : "", x, y, font_size, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_close_window(void) {
    g_aster_gfx_open = 0;
#if defined(ASTER_HAS_RAYLIB)
    CloseWindow();
#else
    printf("[NeuroAster GFX] Window closed after %d frames\n", g_aster_gfx_frame);
#endif
    return 0;
}

static int aster_gfx_is_key_down(int key) {
#if defined(ASTER_HAS_RAYLIB)
    return IsKeyDown(key) ? 1 : 0;
#else
    if (g_aster_gfx_frame == 1 && (key == 87 || key == 262 || key == 32)) return 1;
    return 0;
#endif
}

static int aster_gfx_begin_mode_3d(double cx, double cy, double cz, double tx, double ty, double tz) {
#if defined(ASTER_HAS_RAYLIB)
    Camera3D cam = { 0 };
    cam.position = (Vector3){ (float)cx, (float)cy, (float)cz };
    cam.target = (Vector3){ (float)tx, (float)ty, (float)tz };
    cam.up = (Vector3){ 0.0f, 1.0f, 0.0f };
    cam.fovy = 45.0f;
    cam.projection = CAMERA_PERSPECTIVE;
    BeginMode3D(cam);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Camera] pos=(%.2f, %.2f, %.2f) -> target=(%.2f, %.2f, %.2f)\n", cx, cy, cz, tx, ty, tz);
    }
#endif
    return 0;
}

static int aster_gfx_end_mode_3d(void) {
#if defined(ASTER_HAS_RAYLIB)
    EndMode3D();
#endif
    return 0;
}

static int aster_gfx_draw_grid(int slices, double spacing) {
#if defined(ASTER_HAS_RAYLIB)
    DrawGrid(slices, (float)spacing);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Grid] slices=%d spacing=%.2f\n", slices, spacing);
    }
#endif
    return 0;
}

static int aster_gfx_draw_cube(double x, double y, double z, double w, double h, double d, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    DrawCube(pos, (float)w, (float)h, (float)d, c);
    DrawCubeWires(pos, (float)w, (float)h, (float)d, BLACK);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Cube] pos=(%.2f, %.2f, %.2f) size=(%.2f, %.2f, %.2f) rgb(%d,%d,%d)\n",
               x, y, z, w, h, d, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_sphere(double x, double y, double z, double radius, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    DrawSphere(pos, (float)radius, c);
    DrawSphereWires(pos, (float)radius, 12, 12, DARKGRAY);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Sphere] pos=(%.2f, %.2f, %.2f) r=%.2f rgb(%d,%d,%d)\n", x, y, z, radius, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_cylinder(double x, double y, double z, double radius_top, double radius_bottom, double height, int slices, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    int sl = slices > 2 ? slices : 16;
    DrawCylinder(pos, (float)radius_top, (float)radius_bottom, (float)height, sl, c);
    DrawCylinderWires(pos, (float)radius_top, (float)radius_bottom, (float)height, sl, BLACK);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Cylinder] pos=(%.2f, %.2f, %.2f) rTop=%.2f rBot=%.2f h=%.2f rgb(%d,%d,%d)\n",
               x, y, z, radius_top, radius_bottom, height, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_line_3d(double x1, double y1, double z1, double x2, double y2, double z2, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawLine3D((Vector3){ (float)x1, (float)y1, (float)z1 }, (Vector3){ (float)x2, (float)y2, (float)z2 }, c);
#endif
    return 0;
}

static int aster_gfx_get_mouse_x(void) {
#if defined(ASTER_HAS_RAYLIB)
    return GetMouseX();
#else
    return g_aster_gfx_w / 2;
#endif
}

static int aster_gfx_get_mouse_y(void) {
#if defined(ASTER_HAS_RAYLIB)
    return GetMouseY();
#else
    return g_aster_gfx_h / 2;
#endif
}

static int aster_gfx_is_mouse_down(int button) {
#if defined(ASTER_HAS_RAYLIB)
    return IsMouseButtonDown(button) ? 1 : 0;
#else
    (void)button;
    return 0;
#endif
}
#endif
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
#include <math.h>
#if !defined(_WIN32) && !defined(__linux__) && !defined(__APPLE__)
__attribute__((weak)) int printf(const char *fmt, ...) { (void)fmt; return 0; }
#endif

extern void aster_gpio_mode(int64_t, int64_t);
extern void aster_gpio_write(int64_t, bool);
extern bool aster_gpio_read(int64_t);
extern void aster_uart_init(int64_t);
extern void aster_uart_write_byte(int64_t);
extern int64_t aster_adc_read(int64_t);
extern void aster_rtos_init();
extern int64_t aster_millis();


int main(void);

int main(void) {
#line 13 "C:/Users/hp/NeuroAster-Next/blink.ast"
    aster_gpio_mode(5, 1);
#line 14 "C:/Users/hp/NeuroAster-Next/blink.ast"
    aster_uart_init(9600);
#line 15 "C:/Users/hp/NeuroAster-Next/blink.ast"
    aster_rtos_init();
#line 16 "C:/Users/hp/NeuroAster-Next/blink.ast"
    int64_t t_led = 0;
#line 17 "C:/Users/hp/NeuroAster-Next/blink.ast"
    int64_t t_uart = 0;
#line 18 "C:/Users/hp/NeuroAster-Next/blink.ast"
    while (true) {
#line 19 "C:/Users/hp/NeuroAster-Next/blink.ast"
        int64_t now = aster_millis();
#line 20 "C:/Users/hp/NeuroAster-Next/blink.ast"
        if ((((now - t_led)) >= 500)) {
#line 21 "C:/Users/hp/NeuroAster-Next/blink.ast"
            t_led = now;
#line 22 "C:/Users/hp/NeuroAster-Next/blink.ast"
            aster_gpio_write(5, (!aster_gpio_read(5)));
        }
        if ((((now - t_uart)) >= 100)) {
#line 25 "C:/Users/hp/NeuroAster-Next/blink.ast"
            t_uart = now;
#line 26 "C:/Users/hp/NeuroAster-Next/blink.ast"
            int64_t val = aster_adc_read(0);
#line 27 "C:/Users/hp/NeuroAster-Next/blink.ast"
            aster_uart_write_byte((val / 4));
        };
    }
    return 0;
}


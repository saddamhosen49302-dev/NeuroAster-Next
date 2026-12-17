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


int64_t forward(int64_t seed);
int main(void);

int64_t forward(int64_t seed) {
#line 3 "./bench/cnn_conv2d_int8.ast"
    char X_q[192] = {((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127))};
#line 4 "./bench/cnn_conv2d_int8.ast"
    char W_q[108] = {((char)(24)), ((char)(((-7)))), ((char)(31)), ((char)(74)), ((char)(((-11)))), ((char)(((-11)))), ((char)(77)), ((char)(37)), ((char)(((-23)))), ((char)(26)), ((char)(((-22)))), ((char)(((-23)))), ((char)(12)), ((char)(((-93)))), ((char)(((-84)))), ((char)(((-27)))), ((char)(((-49)))), ((char)(15)), ((char)(((-44)))), ((char)(((-68)))), ((char)(71)), ((char)(((-11)))), ((char)(3)), ((char)(((-69)))), ((char)(((-26)))), ((char)(5)), ((char)(((-56)))), ((char)(18)), ((char)(((-29)))), ((char)(((-14)))), ((char)(((-29)))), ((char)(90)), ((char)(((-1)))), ((char)(((-51)))), ((char)(40)), ((char)(((-59)))), ((char)(10)), ((char)(((-95)))), ((char)(((-64)))), ((char)(10)), ((char)(36)), ((char)(8)), ((char)(((-6)))), ((char)(((-15)))), ((char)(((-72)))), ((char)(((-35)))), ((char)(((-22)))), ((char)(51)), ((char)(17)), ((char)(((-85)))), ((char)(16)), ((char)(((-19)))), ((char)(((-33)))), ((char)(30)), ((char)(50)), ((char)(45)), ((char)(((-41)))), ((char)(((-15)))), ((char)(16)), ((char)(47)), ((char)(((-23)))), ((char)(((-9)))), ((char)(((-54)))), ((char)(((-58)))), ((char)(39)), ((char)(66)), ((char)(((-3)))), ((char)(49)), ((char)(18)), ((char)(((-31)))), ((char)(18)), ((char)(75)), ((char)(((-2)))), ((char)(76)), ((char)(((-127)))), ((char)(40)), ((char)(4)), ((char)(((-14)))), ((char)(4)), ((char)(((-96)))), ((char)(((-11)))), ((char)(17)), ((char)(72)), ((char)(((-25)))), ((char)(((-39)))), ((char)(((-24)))), ((char)(44)), ((char)(16)), ((char)(((-26)))), ((char)(25)), ((char)(5)), ((char)(47)), ((char)(((-34)))), ((char)(((-16)))), ((char)(((-19)))), ((char)(((-71)))), ((char)(14)), ((char)(13)), ((char)(0)), ((char)(((-11)))), ((char)(((-69)))), ((char)(((-20)))), ((char)(((-17)))), ((char)(((-39)))), ((char)(((-8)))), ((char)(20)), ((char)(91)), ((char)(8))};
#line 5 "./bench/cnn_conv2d_int8.ast"
    X_q[(seed % 192)] = ((char)(((((seed * 31)) % 127))));
#line 6 "./bench/cnn_conv2d_int8.ast"
    int64_t B_q[4] = {0};
#line 7 "./bench/cnn_conv2d_int8.ast"
    int64_t conv_out[144] = {0};
#line 8 "./bench/cnn_conv2d_int8.ast"
    int64_t _oc = 0;
#line 9 "./bench/cnn_conv2d_int8.ast"
    while ((_oc < 4)) {
#line 10 "./bench/cnn_conv2d_int8.ast"
        int64_t _i = 0;
#line 11 "./bench/cnn_conv2d_int8.ast"
        while ((_i < 6)) {
#line 12 "./bench/cnn_conv2d_int8.ast"
            int64_t _j = 0;
#line 13 "./bench/cnn_conv2d_int8.ast"
            while ((_j < 6)) {
#line 14 "./bench/cnn_conv2d_int8.ast"
                int64_t _sum = 0;
#line 15 "./bench/cnn_conv2d_int8.ast"
                int64_t _ic = 0;
#line 16 "./bench/cnn_conv2d_int8.ast"
                while ((_ic < 3)) {
#line 17 "./bench/cnn_conv2d_int8.ast"
                    int64_t _ki = 0;
#line 18 "./bench/cnn_conv2d_int8.ast"
                    while ((_ki < 3)) {
#line 19 "./bench/cnn_conv2d_int8.ast"
                        int64_t _kj = 0;
#line 20 "./bench/cnn_conv2d_int8.ast"
                        while ((_kj < 3)) {
#line 21 "./bench/cnn_conv2d_int8.ast"
                            _sum = (_sum + ((((int64_t)(X_q[(((_ic * 64) + (((_i + _ki)) * 8)) + ((_j + _kj)))]))) * (((int64_t)(W_q[((((_oc * 27) + (_ic * 9)) + (_ki * 3)) + _kj)])))));
#line 22 "./bench/cnn_conv2d_int8.ast"
                            _kj = (_kj + 1);
                        }
#line 24 "./bench/cnn_conv2d_int8.ast"
                        _ki = (_ki + 1);
                    }
#line 26 "./bench/cnn_conv2d_int8.ast"
                    _ic = (_ic + 1);
                }
#line 28 "./bench/cnn_conv2d_int8.ast"
                _sum = (_sum + B_q[_oc]);
#line 29 "./bench/cnn_conv2d_int8.ast"
                _sum = (((_sum < 0)) ? 0 : _sum);
#line 30 "./bench/cnn_conv2d_int8.ast"
                conv_out[(((_oc * 36) + (_i * 6)) + _j)] = _sum;
#line 31 "./bench/cnn_conv2d_int8.ast"
                _j = (_j + 1);
            }
#line 33 "./bench/cnn_conv2d_int8.ast"
            _i = (_i + 1);
        }
#line 35 "./bench/cnn_conv2d_int8.ast"
        _oc = (_oc + 1);
    }
#line 37 "./bench/cnn_conv2d_int8.ast"
    int64_t pool_out[36] = {0};
#line 38 "./bench/cnn_conv2d_int8.ast"
    int64_t _mp_c = 0;
#line 39 "./bench/cnn_conv2d_int8.ast"
    while ((_mp_c < 4)) {
#line 40 "./bench/cnn_conv2d_int8.ast"
        int64_t _mp_i = 0;
#line 41 "./bench/cnn_conv2d_int8.ast"
        while ((_mp_i < 3)) {
#line 42 "./bench/cnn_conv2d_int8.ast"
            int64_t _mp_j = 0;
#line 43 "./bench/cnn_conv2d_int8.ast"
            while ((_mp_j < 3)) {
#line 44 "./bench/cnn_conv2d_int8.ast"
                int64_t _mp_max = conv_out[(((_mp_c * 36) + (((_mp_i * 2)) * 6)) + (_mp_j * 2))];
#line 45 "./bench/cnn_conv2d_int8.ast"
                int64_t _mp_ki = 0;
#line 46 "./bench/cnn_conv2d_int8.ast"
                while ((_mp_ki < 2)) {
#line 47 "./bench/cnn_conv2d_int8.ast"
                    int64_t _mp_kj = 0;
#line 48 "./bench/cnn_conv2d_int8.ast"
                    while ((_mp_kj < 2)) {
#line 49 "./bench/cnn_conv2d_int8.ast"
                        int64_t _mp_v = conv_out[(((_mp_c * 36) + ((((_mp_i * 2) + _mp_ki)) * 6)) + (((_mp_j * 2) + _mp_kj)))];
#line 50 "./bench/cnn_conv2d_int8.ast"
                        _mp_max = (((_mp_v > _mp_max)) ? _mp_v : _mp_max);
#line 51 "./bench/cnn_conv2d_int8.ast"
                        _mp_kj = (_mp_kj + 1);
                    }
#line 53 "./bench/cnn_conv2d_int8.ast"
                    _mp_ki = (_mp_ki + 1);
                }
#line 55 "./bench/cnn_conv2d_int8.ast"
                pool_out[(((_mp_c * 9) + (_mp_i * 3)) + _mp_j)] = _mp_max;
#line 56 "./bench/cnn_conv2d_int8.ast"
                _mp_j = (_mp_j + 1);
            }
#line 58 "./bench/cnn_conv2d_int8.ast"
            _mp_i = (_mp_i + 1);
        }
#line 60 "./bench/cnn_conv2d_int8.ast"
        _mp_c = (_mp_c + 1);
    }
#line 62 "./bench/cnn_conv2d_int8.ast"
    char W_fc_q[144] = {((char)(8)), ((char)(((-2)))), ((char)(((-63)))), ((char)(((-1)))), ((char)(2)), ((char)(81)), ((char)(((-6)))), ((char)(10)), ((char)(((-1)))), ((char)(((-39)))), ((char)(38)), ((char)(25)), ((char)(26)), ((char)(((-30)))), ((char)(46)), ((char)(((-46)))), ((char)(19)), ((char)(72)), ((char)(((-33)))), ((char)(((-19)))), ((char)(3)), ((char)(((-17)))), ((char)(((-51)))), ((char)(2)), ((char)(((-35)))), ((char)(16)), ((char)(((-30)))), ((char)(51)), ((char)(((-26)))), ((char)(((-11)))), ((char)(27)), ((char)(((-41)))), ((char)(7)), ((char)(43)), ((char)(((-53)))), ((char)(6)), ((char)(9)), ((char)(26)), ((char)(((-41)))), ((char)(((-44)))), ((char)(17)), ((char)(10)), ((char)(8)), ((char)(11)), ((char)(((-22)))), ((char)(8)), ((char)(10)), ((char)(((-24)))), ((char)(62)), ((char)(16)), ((char)(((-39)))), ((char)(22)), ((char)(((-32)))), ((char)(26)), ((char)(38)), ((char)(((-27)))), ((char)(32)), ((char)(14)), ((char)(27)), ((char)(63)), ((char)(((-8)))), ((char)(((-25)))), ((char)(((-29)))), ((char)(((-27)))), ((char)(((-3)))), ((char)(11)), ((char)(9)), ((char)(27)), ((char)(0)), ((char)(48)), ((char)(((-9)))), ((char)(90)), ((char)(21)), ((char)(((-28)))), ((char)(((-35)))), ((char)(16)), ((char)(((-7)))), ((char)(24)), ((char)(16)), ((char)(((-2)))), ((char)(((-28)))), ((char)(((-50)))), ((char)(((-15)))), ((char)(28)), ((char)(7)), ((char)(((-41)))), ((char)(6)), ((char)(13)), ((char)(((-29)))), ((char)(5)), ((char)(2)), ((char)(((-38)))), ((char)(12)), ((char)(18)), ((char)(36)), ((char)(35)), ((char)(((-45)))), ((char)(((-31)))), ((char)(17)), ((char)(17)), ((char)(17)), ((char)(127)), ((char)(19)), ((char)(37)), ((char)(31)), ((char)(21)), ((char)(((-10)))), ((char)(25)), ((char)(((-25)))), ((char)(((-8)))), ((char)(((-16)))), ((char)(3)), ((char)(76)), ((char)(((-62)))), ((char)(23)), ((char)(((-53)))), ((char)(((-16)))), ((char)(36)), ((char)(2)), ((char)(((-36)))), ((char)(((-24)))), ((char)(22)), ((char)(((-24)))), ((char)(7)), ((char)(2)), ((char)(((-21)))), ((char)(71)), ((char)(21)), ((char)(((-67)))), ((char)(6)), ((char)(((-22)))), ((char)(28)), ((char)(((-26)))), ((char)(((-4)))), ((char)(17)), ((char)(29)), ((char)(((-40)))), ((char)(((-11)))), ((char)(((-16)))), ((char)(((-22)))), ((char)(58)), ((char)(13)), ((char)(((-42)))), ((char)(30))};
#line 63 "./bench/cnn_conv2d_int8.ast"
    int64_t B_fc_q[4] = {0};
#line 64 "./bench/cnn_conv2d_int8.ast"
    int64_t logits[4] = {0};
#line 65 "./bench/cnn_conv2d_int8.ast"
    int64_t _fc_oc = 0;
#line 66 "./bench/cnn_conv2d_int8.ast"
    while ((_fc_oc < 4)) {
#line 67 "./bench/cnn_conv2d_int8.ast"
        int64_t _fc_sum = 0;
#line 68 "./bench/cnn_conv2d_int8.ast"
        int64_t _fc_k = 0;
#line 69 "./bench/cnn_conv2d_int8.ast"
        while ((_fc_k < 36)) {
#line 70 "./bench/cnn_conv2d_int8.ast"
            _fc_sum = (_fc_sum + ((((int64_t)(pool_out[_fc_k]))) * (((int64_t)(W_fc_q[((_fc_k * 4) + _fc_oc)])))));
#line 71 "./bench/cnn_conv2d_int8.ast"
            _fc_k = (_fc_k + 1);
        }
#line 73 "./bench/cnn_conv2d_int8.ast"
        _fc_sum = (_fc_sum + B_fc_q[_fc_oc]);
#line 74 "./bench/cnn_conv2d_int8.ast"
        logits[_fc_oc] = _fc_sum;
#line 75 "./bench/cnn_conv2d_int8.ast"
        _fc_oc = (_fc_oc + 1);
    }
#line 77 "./bench/cnn_conv2d_int8.ast"
    int64_t ret = 0;
#line 78 "./bench/cnn_conv2d_int8.ast"
    int64_t _best = logits[0];
#line 79 "./bench/cnn_conv2d_int8.ast"
    int64_t _idx = 1;
#line 80 "./bench/cnn_conv2d_int8.ast"
    while ((_idx < 4)) {
#line 81 "./bench/cnn_conv2d_int8.ast"
        if ((logits[_idx] > _best)) {
#line 82 "./bench/cnn_conv2d_int8.ast"
            _best = logits[_idx];
#line 83 "./bench/cnn_conv2d_int8.ast"
            ret = _idx;
        }
#line 85 "./bench/cnn_conv2d_int8.ast"
        _idx = (_idx + 1);
    }
#line 87 "./bench/cnn_conv2d_int8.ast"
    return ret;
}

int main(void) {
#line 90 "./bench/cnn_conv2d_int8.ast"
    int64_t acc = 0;
#line 91 "./bench/cnn_conv2d_int8.ast"
    int64_t iter = 0;
#line 92 "./bench/cnn_conv2d_int8.ast"
    while ((iter < 100000)) {
#line 93 "./bench/cnn_conv2d_int8.ast"
        acc = (acc + forward(iter));
#line 94 "./bench/cnn_conv2d_int8.ast"
        iter = (iter + 1);
    }
#line 96 "./bench/cnn_conv2d_int8.ast"
    return (acc % 10000);
}


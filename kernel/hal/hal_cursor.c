/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Monolithic2ic Scaled 16x16 Save-Under / Restore Software Cursor Engine
 */
#include "hal.h"
#include <stdio.h>
#include <string.h>

#define CUR_W 16
#define CUR_H 16
#define CUR_MAX_SCALE 3
#define MAX_FRAMES 9

typedef struct {
    char name[32];
    int hot_x;
    int hot_y;
    uint32_t pixels[CUR_H][CUR_W]; /* 0 = transparent */
} mn2_cursor_frame_t;

static mn2_cursor_frame_t g_frames[MAX_FRAMES];
static int g_frame_count = 0;
static mn2_cursor_state_t g_state = CURSOR_ARROW;
static int g_busy_subframe = 0;
static uint64_t g_last_busy_ms = 0;
static int g_scale = 1;

static uint32_t g_save_under[CUR_H * CUR_MAX_SCALE][CUR_W * CUR_MAX_SCALE];
static int g_prev_x = -100, g_prev_y = -100;
static int g_prev_hot_x = 0, g_prev_hot_y = 0;
static int g_prev_scale = 1;
static bool g_has_saved = false;

static uint32_t map_char_color(char c) {
    switch (c) {
        case '#': return 0xFF56565E;
        case 'W': return 0xFFFFFFFF;
        case 'O': return 0xFFFF6A00;
        case 'A': return 0xFFFF9E44;
        default:  return 0x00000000; /* transparent */
    }
}

int hal_cursor_load(const char *mn2cur_path) {
    const char *path = mn2cur_path ? mn2cur_path : "/mn2/config/cursors/default.mn2cur";
    FILE *f = fopen(path, "r");
    if (!f) return -1;

    g_frame_count = 0;
    char line[128];
    int row = -1;
    while (fgets(line, sizeof(line), f)) {
        line[strcspn(line, "\r\n")] = '\0';
        if (line[0] == '\0') continue;
        if (line[0] == '[') {
            if (g_frame_count >= MAX_FRAMES) break;
            mn2_cursor_frame_t *cf = &g_frames[g_frame_count];
            memset(cf, 0, sizeof(*cf));
            if (sscanf(line, "[%31s %d %d]", cf->name, &cf->hot_x, &cf->hot_y) >= 1) {
                g_frame_count++;
                row = 0;
            }
            continue;
        }
        if (row >= 0 && row < CUR_H && g_frame_count > 0) {
            bool valid_row = strlen(line) == CUR_W;
            for (int col = 0; valid_row && col < CUR_W; col++) {
                if (line[col] != '.' && line[col] != '#' && line[col] != 'W' &&
                    line[col] != 'O' && line[col] != 'A') {
                    valid_row = false;
                }
            }
            if (!valid_row) continue;

            mn2_cursor_frame_t *cf = &g_frames[g_frame_count - 1];
            for (int col = 0; col < CUR_W; col++) {
                cf->pixels[row][col] = map_char_color(line[col]);
            }
            row++;
            continue;
        }
        if (line[0] == '#') continue;
    }
    fclose(f);
    return g_frame_count > 0 ? 0 : -1;
}

void hal_cursor_set_state(mn2_cursor_state_t state) {
    if (state < CURSOR_COUNT) g_state = state;
}

void hal_cursor_set_scale(int scale) {
    if (scale < 1) scale = 1;
    if (scale > CUR_MAX_SCALE) scale = CUR_MAX_SCALE;
    g_scale = scale;
}

static const mn2_cursor_frame_t *active_frame(void) {
    if (g_frame_count == 0) return NULL;
    const char *target = "ARROW";
    switch (g_state) {
        case CURSOR_ARROW:     target = "ARROW"; break;
        case CURSOR_IBEAM:     target = "IBEAM"; break;
        case CURSOR_HAND:      target = "HAND"; break;
        case CURSOR_RESIZE:    target = "RESIZE"; break;
        case CURSOR_CROSSHAIR: target = "CROSSHAIR"; break;
        case CURSOR_BUSY:
            switch (g_busy_subframe & 3) {
                case 0: target = "BUSY_0"; break;
                case 1: target = "BUSY_1"; break;
                case 2: target = "BUSY_2"; break;
                default: target = "BUSY_3"; break;
            }
            break;
        default: break;
    }
    for (int i = 0; i < g_frame_count; i++) {
        if (strcmp(g_frames[i].name, target) == 0) return &g_frames[i];
    }
    return &g_frames[0];
}

void hal_cursor_move(mn2_fb_t *fb, int new_x, int new_y) {
    if (!fb || !fb->backbuf) return;
    const mn2_cursor_frame_t *cf = active_frame();
    int hx = cf ? cf->hot_x * g_scale : 0;
    int hy = cf ? cf->hot_y * g_scale : 0;

    /* 1. Restore previous save-under patch */
    if (g_has_saved) {
        int rx = g_prev_x - g_prev_hot_x;
        int ry = g_prev_y - g_prev_hot_y;
        for (int r = 0; r < CUR_H * g_prev_scale; r++) {
            for (int c = 0; c < CUR_W * g_prev_scale; c++) {
                hal_put_pixel(fb, rx + c, ry + r, g_save_under[r][c]);
            }
        }
        hal_fb_mark_dirty(fb, rx, ry, CUR_W * g_prev_scale, CUR_H * g_prev_scale);
    }

    /* 2. Save new under-cursor pixels */
    int nx = new_x - hx;
    int ny = new_y - hy;
    for (int r = 0; r < CUR_H * g_scale; r++) {
        for (int c = 0; c < CUR_W * g_scale; c++) {
            g_save_under[r][c] = hal_get_pixel(fb, nx + c, ny + r);
        }
    }
    g_prev_x = new_x;
    g_prev_y = new_y;
    g_prev_hot_x = hx;
    g_prev_hot_y = hy;
    g_prev_scale = g_scale;
    g_has_saved = true;

    /* 3. Blit cursor sprite (or fallback 8x8 arrow if no .mn2cur loaded) */
    if (cf) {
        for (int r = 0; r < CUR_H; r++) {
            for (int c = 0; c < CUR_W; c++) {
                uint32_t px = cf->pixels[r][c];
                if (px & 0xFF000000U) {
                    for (int sy = 0; sy < g_scale; sy++) {
                        for (int sx = 0; sx < g_scale; sx++) {
                            hal_put_pixel(fb, nx + c * g_scale + sx,
                                          ny + r * g_scale + sy, px & 0x00FFFFFFU);
                        }
                    }
                }
            }
        }
    } else {
        for (int r = 0; r < 10; r++) {
            for (int c = 0; c <= r && c < 8; c++) {
                for (int sy = 0; sy < g_scale; sy++) {
                    for (int sx = 0; sx < g_scale; sx++) {
                        hal_put_pixel(fb, nx + c * g_scale + sx,
                                      ny + r * g_scale + sy,
                                      (c == 0 || r == c) ? 0xFFFFFF : 0xFF6A00);
                    }
                }
            }
        }
    }
    hal_fb_mark_dirty(fb, nx, ny, CUR_W * g_scale, CUR_H * g_scale);
}

void hal_cursor_hide(mn2_fb_t *fb) {
    if (!fb || !fb->backbuf || !g_has_saved) return;
    int x = g_prev_x - g_prev_hot_x;
    int y = g_prev_y - g_prev_hot_y;
    for (int row = 0; row < CUR_H * g_prev_scale; row++) {
        for (int col = 0; col < CUR_W * g_prev_scale; col++) {
            hal_put_pixel(fb, x + col, y + row, g_save_under[row][col]);
        }
    }
    hal_fb_mark_dirty(fb, x, y, CUR_W * g_prev_scale, CUR_H * g_prev_scale);
    g_has_saved = false;
}

void hal_cursor_tick_busy(mn2_fb_t *fb) {
    if (g_state != CURSOR_BUSY) return;
    uint64_t now = hal_ticks_ms();
    if (now - g_last_busy_ms >= 150) {
        g_last_busy_ms = now;
        g_busy_subframe = (g_busy_subframe + 1) & 3;
        if (g_has_saved) hal_cursor_move(fb, g_prev_x, g_prev_y);
    }
}

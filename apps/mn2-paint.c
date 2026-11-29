/* SPDX-License-Identifier: MIT */
/*
 * MN2 Pixel Paint & Capture (mn2-paint)
 * 90s pixel canvas + instant /dev/fb0 PPM screenshot capture
 */
#include "hal.h"
#include <stdio.h>

static void capture_fb_ppm(const mn2_fb_t *fb, const char *path) {
    FILE *f = fopen(path, "wb");
    if (!f) return;
    fprintf(f, "P6\n%u %u\n255\n", fb->width, fb->height);
    for (uint32_t y = 0; y < fb->height; y++) {
        for (uint32_t x = 0; x < fb->width; x++) {
            uint32_t px = hal_get_pixel(fb, (int)x, (int)y);
            unsigned char rgb[3] = {
                (unsigned char)((px >> 16) & 0xFF),
                (unsigned char)((px >> 8) & 0xFF),
                (unsigned char)(px & 0xFF)
            };
            fwrite(rgb, 1, 3, f);
        }
    }
    fclose(f);
}

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);
    hal_cursor_load("/mn2/config/cursors/default.mn2cur");
    hal_cursor_set_state(CURSOR_CROSSHAIR);

    int W = (int)fb.width;
    hal_fb_clear(&fb, theme.bg);
    hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
    hal_draw_text(&fb, 8, 4, "MN2 Pixel Paint | [C] Capture /tmp/mn2-shot.ppm | [Q] Quit", theme.text, theme.accent, false);
    hal_fb_flush_dirty(&fb);

    bool drawing = false;
    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 50) >= 0) {
        if (ev.type == MN2_EV_MOUSE_DOWN) drawing = true;
        else if (ev.type == MN2_EV_MOUSE_UP) drawing = false;
        else if (ev.type == MN2_EV_MOUSE_MOVE) {
            if (drawing && ev.y > 26) hal_fill_rect(&fb, ev.x - 1, ev.y - 1, 3, 3, theme.accent);
            hal_cursor_move(&fb, ev.x, ev.y);
            hal_fb_flush_dirty(&fb);
        } else if (ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == 'q' || ev.ch == 27) break;
            if (ev.ch == 'c') capture_fb_ppm(&fb, "/tmp/mn2-shot.ppm");
        }
    }
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

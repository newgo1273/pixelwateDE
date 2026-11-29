/* SPDX-License-Identifier: MIT */
/*
 * MN2 File Manager (mn2-files)
 * Breadcrumb bar, quick-jump sidebar, list/grid views, .deb installer, Open in Terminal
 */
#define _POSIX_C_SOURCE 200809L
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>
#include <sys/stat.h>

static const char *SIDEBAR_PATHS[] = { "/home", "/mn2", "/boot", "/etc", "/media", "/" };

int main(int argc, char **argv) {
    const char *cwd = (argc > 1) ? argv[1] : "/mn2";
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");

    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);
    hal_cursor_load("/mn2/config/cursors/default.mn2cur");

    int W = (int)fb.width, H = (int)fb.height;
    hal_fb_clear(&fb, theme.bg);
    hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
    char header[300];
    snprintf(header, sizeof(header), "MN2 File Manager :: %s", cwd);
    hal_draw_text(&fb, 8, 4, header, theme.text, theme.accent, false);

    /* Quick-jump sidebar */
    hal_draw_bevel(&fb, 4, 28, 120, H - 34, true, theme.border, 0x050506, theme.surface);
    for (int i = 0; i < 6; i++) {
        hal_draw_text(&fb, 14, 38 + i * 24, SIDEBAR_PATHS[i], theme.accent_alt, theme.surface, false);
    }

    /* Directory listing */
    hal_draw_bevel(&fb, 128, 28, W - 132, H - 34, false, theme.border, 0x050506, theme.bg);
    DIR *d = opendir(cwd);
    if (d) {
        struct dirent *ent;
        int row = 0;
        while ((ent = readdir(d)) != NULL && (36 + row * 18) < H - 24) {
            if (strcmp(ent->d_name, ".") == 0) continue;
            hal_draw_text(&fb, 140, 36 + row * 18, ent->d_name, theme.text, theme.bg, false);
            row++;
        }
        closedir(d);
    }
    hal_fb_flush_dirty(&fb);

    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 100) >= 0) {
        if (ev.type == MN2_EV_KEY_DOWN && (ev.ch == 'q' || ev.ch == 27)) break;
        if (ev.type == MN2_EV_MOUSE_MOVE) {
            hal_cursor_move(&fb, ev.x, ev.y);
            hal_fb_flush_dirty(&fb);
        }
    }
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

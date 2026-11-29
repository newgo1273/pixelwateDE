/* SPDX-License-Identifier: MIT */
/*
 * MN2 Package Center (mn2-pkgui) — Pixel GUI frontend for 392-pkg /var/cache/mn2-repo/
 */
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);

    int W = (int)fb.width, H = (int)fb.height;
    hal_fb_clear(&fb, theme.bg);
    hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
    hal_draw_text(&fb, 8, 4, "MN2 Package Center (392-Package Native APT Repo)", theme.text, theme.accent, false);

    FILE *f = fopen("/var/cache/mn2-repo/Packages", "r");
    int row = 0;
    if (f) {
        char line[256];
        while (fgets(line, sizeof(line), f) && (40 + row * 18) < H - 30) {
            if (strncmp(line, "Package: ", 9) == 0) {
                line[strcspn(line, "\r\n")] = '\0';
                hal_draw_text(&fb, 16, 40 + row * 18, line + 9, theme.accent_alt, theme.bg, false);
                row++;
            }
        }
        fclose(f);
    } else {
        hal_draw_text(&fb, 16, 40, "Run tools/mn2-gen-392-repo.sh to index /var/cache/mn2-repo/", theme.text, theme.bg, false);
    }
    hal_fb_flush_dirty(&fb);

    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 200) >= 0) {
        if (ev.type == MN2_EV_KEY_DOWN && (ev.ch == 'q' || ev.ch == 27)) break;
    }
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

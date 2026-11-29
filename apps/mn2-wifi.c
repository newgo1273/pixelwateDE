/* SPDX-License-Identifier: MIT */
/*
 * MN2 Wi-Fi Manager (mn2-wifi) — Lightweight wpa_supplicant / iw frontend (zero dbus)
 */
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);

    int W = (int)fb.width;
    hal_fb_clear(&fb, theme.bg);
    hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
    hal_draw_text(&fb, 8, 4, "MN2 Wi-Fi Manager (wpa_supplicant / iw)", theme.text, theme.accent, false);
    hal_draw_text(&fb, 16, 44, "Scanning wlan0 via iw... (zero NetworkManager/dbus)", theme.accent_alt, theme.bg, false);
    hal_draw_text(&fb, 16, 72, "[S] Scan SSIDs | [Q] Quit", theme.text, theme.bg, false);
    hal_fb_flush_dirty(&fb);

    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 200) >= 0) {
        if (ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == 'q' || ev.ch == 27) break;
            if (ev.ch == 's') system("iw dev wlan0 scan >/tmp/mn2-wifi.scan 2>/dev/null");
        }
    }
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

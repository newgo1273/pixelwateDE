/* SPDX-License-Identifier: MIT */
/*
 * Monolithic2ic Instant Framebuffer Screen Lock (mn2-lock)
 */
#define _XOPEN_SOURCE 700
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <shadow.h>
#include <crypt.h>

static bool verify_user_pass(const char *user, const char *pass) {
    struct spwd *sp = getspnam(user);
    if (!sp || !sp->sp_pwdp || sp->sp_pwdp[0] == '*' || sp->sp_pwdp[0] == '!') {
        return true; /* Passwordless dev/live account */
    }
    char *hashed = crypt(pass, sp->sp_pwdp);
    return hashed && strcmp(hashed, sp->sp_pwdp) == 0;
}

int main(int argc, char **argv) {
    const char *user = getenv("MN2_USER");
    if (!user) user = getenv("USER");
    if (!user) user = "mn2";
    (void)argc; (void)argv;

    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");

    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);

    int box_w = 340, box_h = 150;
    int bx = ((int)fb.width - box_w) / 2;
    int by = ((int)fb.height - box_h) / 2;

    char pass[64] = {0};
    int plen = 0;
    char status[64] = "Enter password to unlock";

    for (;;) {
        hal_fb_clear(&fb, theme.bg);
        hal_draw_bevel(&fb, bx, by, box_w, box_h, true, theme.border, 0x050506, theme.surface);
        hal_fill_rect(&fb, bx + 2, by + 2, box_w - 4, 24, theme.accent);
        hal_draw_text(&fb, bx + 10, by + 6, "MN2-LOCK :: SESSION LOCKED", theme.text, theme.accent, false);

        char uline[80];
        snprintf(uline, sizeof(uline), "User: %s", user);
        hal_draw_text(&fb, bx + 16, by + 40, uline, theme.text, theme.surface, false);

        hal_draw_bevel(&fb, bx + 16, by + 66, box_w - 32, 26, false, theme.border, 0x050506, theme.bg);
        char stars[65];
        memset(stars, '*', (size_t)plen);
        stars[plen] = '\0';
        hal_draw_text(&fb, bx + 22, by + 71, stars, theme.accent_alt, theme.bg, false);
        hal_draw_text(&fb, bx + 16, by + 106, status, theme.accent_alt, theme.surface, false);
        hal_fb_flush_dirty(&fb);

        mn2_input_event_t ev;
        if (hal_input_poll(&ev, 100) > 0 && ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == '\n' || ev.ch == '\r') {
                if (verify_user_pass(user, pass)) break;
                plen = 0;
                pass[0] = '\0';
                snprintf(status, sizeof(status), "Invalid password!");
            } else if ((ev.ch == 8 || ev.ch == 127) && plen > 0) {
                pass[--plen] = '\0';
            } else if (ev.ch >= 32 && ev.ch < 127 && plen < 60) {
                pass[plen++] = ev.ch;
                pass[plen] = '\0';
            }
        }
    }

    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

/* SPDX-License-Identifier: MIT */
/*
 * Monolithic2ic Login Greeter (Framebuffer Dark-Orange + TUI [Se] mode)
 */
#define _XOPEN_SOURCE 700
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <shadow.h>
#include <crypt.h>

static const char *WMDE_OPTIONS[] = { "P", "K", "XC", "QE", "G", "LXQ", "LXD", "TTY" };
static const char *WMDE_LABELS[]  = {
    "[P] PixelwateDE", "[K] KDE", "[XC] XFCE", "[QE] QE",
    "[G] GNOME", "[LXQ] LXQt", "[LXD] LXDE", "[TTY] Console"
};

static bool check_autologin(char *out_user, size_t sz) {
    FILE *f = fopen("/mn2/config/session.conf", "r");
    if (!f) return false;
    char line[256];
    bool found = false;
    while (fgets(line, sizeof(line), f)) {
        char val[128] = {0};
        if (sscanf(line, "AUTOLOGIN_USER=\"%127[^\"]\"", val) == 1 && val[0] != '\0') {
            snprintf(out_user, sz, "%s", val);
            found = true;
            break;
        }
    }
    fclose(f);
    return found;
}

static bool auth_user(const char *user, const char *pass) {
    struct spwd *sp = getspnam(user);
    if (!sp) return strcmp(user, "mn2") == 0 || strcmp(user, "root") == 0;
    if (!sp->sp_pwdp || sp->sp_pwdp[0] == '*' || sp->sp_pwdp[0] == '!') return true;
    char *h = crypt(pass, sp->sp_pwdp);
    return h && strcmp(h, sp->sp_pwdp) == 0;
}

static int run_tui_login(void) {
    char user[64] = "mn2";
    char pass[64] = {0};
    char wmde[16] = "TTY";

    printf("\033[2J\033[H");
    printf("\033[38;2;255;106;0mMonolithic2ic 1.0.0 \"Rocket\" [MLTK-1-0-0-MN2]\033[0m\n");
    printf("\"Pixelated Operating system\" — TUI Login\n\n");
    printf("Username [mn2]: ");
    fflush(stdout);
    if (fgets(user, sizeof(user), stdin)) {
        user[strcspn(user, "\r\n")] = '\0';
        if (user[0] == '\0') strcpy(user, "mn2");
    }
    printf("Password: ");
    fflush(stdout);
    if (fgets(pass, sizeof(pass), stdin)) {
        pass[strcspn(pass, "\r\n")] = '\0';
    }
    printf("WMDE [P/K/XC/QE/G/LXQ/LXD/TTY] (default P): ");
    fflush(stdout);
    if (fgets(wmde, sizeof(wmde), stdin)) {
        wmde[strcspn(wmde, "\r\n")] = '\0';
        if (wmde[0] == '\0') strcpy(wmde, "P");
    }

    if (auth_user(user, pass)) {
        execl("/mn2/apps/mn2-session", "mn2-session", user, wmde, (char *)NULL);
    }
    fprintf(stderr, "Authentication failed.\n");
    return 1;
}

int main(int argc, char **argv) {
    char autouser[64] = {0};
    if (check_autologin(autouser, sizeof(autouser))) {
        execl("/mn2/apps/mn2-session", "mn2-session", autouser, "P", (char *)NULL);
    }

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--tui") == 0) return run_tui_login();
    }

    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");

    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return run_tui_login();
    hal_input_init((int)fb.width, (int)fb.height);
    hal_cursor_load("/mn2/config/cursors/default.mn2cur");

    int box_w = 380, box_h = 220;
    int bx = ((int)fb.width - box_w) / 2;
    int by = ((int)fb.height - box_h) / 2;

    char user[64] = "mn2";
    char pass[64] = {0};
    int ulen = 3, plen = 0;
    int focus = 1; /* 0 = user, 1 = pass */
    int wmde_idx = 0;
    char msg[64] = "Tab: switch field | F2: cycle WMDE";

    for (;;) {
        hal_fb_clear(&fb, theme.bg);
        hal_draw_text(&fb, 16, 16, "Monolithic2ic 1.0.0 \"Rocket\" [MN2D-SP]", theme.accent, theme.bg, false);
        hal_draw_text(&fb, 16, 36, "\"Pixelated Operating system\" | MLTK-1-0-0-MN2", theme.accent_alt, theme.bg, false);

        hal_draw_bevel(&fb, bx, by, box_w, box_h, true, theme.border, 0x050506, theme.surface);
        hal_fill_rect(&fb, bx + 2, by + 2, box_w - 4, 24, theme.accent);
        hal_draw_text(&fb, bx + 10, by + 6, "MN2-LOGIN :: AUTHENTICATE", theme.text, theme.accent, false);

        hal_draw_text(&fb, bx + 16, by + 40, "User:", theme.text, theme.surface, false);
        hal_draw_bevel(&fb, bx + 90, by + 36, box_w - 110, 24, false,
                       focus == 0 ? theme.accent : theme.border, 0x050506, theme.bg);
        hal_draw_text(&fb, bx + 96, by + 40, user, theme.text, theme.bg, false);

        hal_draw_text(&fb, bx + 16, by + 76, "Pass:", theme.text, theme.surface, false);
        hal_draw_bevel(&fb, bx + 90, by + 72, box_w - 110, 24, false,
                       focus == 1 ? theme.accent : theme.border, 0x050506, theme.bg);
        char stars[65];
        memset(stars, '*', (size_t)plen);
        stars[plen] = '\0';
        hal_draw_text(&fb, bx + 96, by + 76, stars, theme.accent_alt, theme.bg, false);

        hal_draw_text(&fb, bx + 16, by + 114, "WMDE:", theme.text, theme.surface, false);
        hal_draw_bevel(&fb, bx + 90, by + 110, box_w - 110, 24, true, theme.border, 0x050506, theme.surface);
        hal_draw_text(&fb, bx + 96, by + 114, WMDE_LABELS[wmde_idx], theme.accent_alt, theme.surface, false);

        hal_draw_bevel(&fb, bx + box_w - 110, by + 150, 90, 28, true, theme.border, 0x050506, theme.accent);
        hal_draw_text(&fb, bx + box_w - 92, by + 156, "LOGIN", theme.text, theme.accent, false);

        hal_draw_text(&fb, bx + 16, by + 190, msg, theme.text, theme.surface, false);
        hal_fb_flush_dirty(&fb);

        mn2_input_event_t ev;
        if (hal_input_poll(&ev, 100) > 0) {
            if (ev.type == MN2_EV_MOUSE_MOVE) {
                hal_cursor_move(&fb, ev.x, ev.y);
            } else if (ev.type == MN2_EV_MOUSE_DOWN) {
                if (ev.x >= bx + 90 && ev.x <= bx + box_w - 20 && ev.y >= by + 110 && ev.y <= by + 134) {
                    wmde_idx = (wmde_idx + 1) % 8;
                } else if (ev.x >= bx + box_w - 110 && ev.x <= bx + box_w - 20 && ev.y >= by + 150 && ev.y <= by + 178) {
                    if (auth_user(user, pass)) break;
                    snprintf(msg, sizeof(msg), "Authentication failed!");
                }
            } else if (ev.type == MN2_EV_KEY_DOWN) {
                if (ev.ch == '\t') {
                    focus = 1 - focus;
                } else if (ev.ch == '\n' || ev.ch == '\r') {
                    if (auth_user(user, pass)) break;
                    plen = 0; pass[0] = '\0';
                    snprintf(msg, sizeof(msg), "Authentication failed!");
                } else if (ev.ch == 8 || ev.ch == 127) {
                    if (focus == 0 && ulen > 0) user[--ulen] = '\0';
                    else if (focus == 1 && plen > 0) pass[--plen] = '\0';
                } else if (ev.ch >= 32 && ev.ch < 127) {
                    if (focus == 0 && ulen < 60) { user[ulen++] = ev.ch; user[ulen] = '\0'; }
                    else if (focus == 1 && plen < 60) { pass[plen++] = ev.ch; pass[plen] = '\0'; }
                }
            }
        }
    }

    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    execl("/mn2/apps/mn2-session", "mn2-session", user, WMDE_OPTIONS[wmde_idx], (char *)NULL);
    return 0;
}

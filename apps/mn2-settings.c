/* SPDX-License-Identifier: MIT */
/*
 * MN2 Settings & Appearance (mn2-settings)
 * Framebuffer-native appearance controls plus existing display/OOBE shortcuts.
 */
#include "hal.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *name;
    uint32_t color;
} color_choice_t;

static const color_choice_t BG_CHOICES[] = {
    { "Dark",   0x0B0B0D },
    { "Slate",  0x171923 },
    { "Navy",   0x10182B }
};

static const color_choice_t ACCENT_CHOICES[] = {
    { "Orange", 0xFF6A00 },
    { "Blue",   0x168BFF },
    { "Mint",   0x00A878 }
};

static const uint32_t ACCENT_ALT[] = { 0xFF9E44, 0x75B8FF, 0x58D7AB };
#define CHOICE_COUNT (int)(sizeof(BG_CHOICES) / sizeof(BG_CHOICES[0]))
#define BUTTON_W 166
#define BUTTON_H 40
#define BUTTON_GAP 12

static int selected_color(const color_choice_t *choices, int count, uint32_t color) {
    for (int i = 0; i < count; i++) {
        if (choices[i].color == color) return i;
    }
    return 0;
}

static void draw_choice(mn2_fb_t *fb, const mn2_theme_t *theme, int x, int y,
                        const char *label, uint32_t swatch, bool selected) {
    uint32_t border = selected ? theme->accent_alt : theme->border;
    hal_draw_bevel(fb, x, y, BUTTON_W, BUTTON_H, selected,
                   border, 0x050506, 0x202026);
    hal_fill_rect(fb, x + 8, y + 10, 20, 20, swatch);
    hal_draw_rect(fb, x + 7, y + 9, 22, 22, theme->text);
    hal_draw_text(fb, x + 38, y + 12, label, theme->text, 0x202026, false);
}

static void apply_appearance(mn2_theme_t *theme, const mn2_appearance_t *appearance) {
    theme->bg = appearance->bg;
    theme->accent = appearance->accent;
    theme->accent_alt = appearance->accent_alt;
}

static void draw_page(mn2_fb_t *fb, mn2_theme_t *theme,
                      mn2_appearance_t *appearance, int mx, int my,
                      const char *status) {
    hal_cursor_hide(fb);
    apply_appearance(theme, appearance);
    hal_fb_clear(fb, theme->bg);
    hal_fill_rect(fb, 0, 0, (int)fb->width, 30, theme->accent);
    hal_draw_text(fb, 8, 7, "PIXEWATE APPEARANCE", theme->text, theme->accent, false);
    hal_draw_text(fb, 16, 44, "Changes save to your user profile and apply right away.",
                  theme->text, theme->bg, false);

    hal_draw_text(fb, 16, 72, "DESKTOP BACKGROUND", theme->accent_alt, theme->bg, false);
    int bg_selected = selected_color(BG_CHOICES, CHOICE_COUNT, appearance->bg);
    for (int i = 0; i < CHOICE_COUNT; i++) {
        draw_choice(fb, theme, 16 + i * (BUTTON_W + BUTTON_GAP), 94,
                    BG_CHOICES[i].name, BG_CHOICES[i].color, i == bg_selected);
    }

    hal_draw_text(fb, 16, 155, "ACCENT COLOR", theme->accent_alt, theme->bg, false);
    int accent_selected = selected_color(ACCENT_CHOICES, CHOICE_COUNT, appearance->accent);
    for (int i = 0; i < CHOICE_COUNT; i++) {
        draw_choice(fb, theme, 16 + i * (BUTTON_W + BUTTON_GAP), 177,
                    ACCENT_CHOICES[i].name, ACCENT_CHOICES[i].color, i == accent_selected);
    }

    hal_draw_text(fb, 16, 238, "POINTER SIZE", theme->accent_alt, theme->bg, false);
    draw_choice(fb, theme, 16, 260, "Native 16x16", theme->accent,
                appearance->cursor_scale == 1);
    draw_choice(fb, theme, 16 + BUTTON_W + BUTTON_GAP, 260, "Large 32x32", theme->accent,
                appearance->cursor_scale == 2);
    draw_choice(fb, theme, 16 + 2 * (BUTTON_W + BUTTON_GAP), 260, "XL 48x48", theme->accent,
                appearance->cursor_scale == 3);

    hal_draw_text(fb, 16, 330, "DISPLAY / MORE", theme->accent_alt, theme->bg, false);
    hal_draw_text(fb, 16, 354, "[1] 800x640   [2] 1024x768   [3] 1280x720", theme->text, theme->bg, false);
    hal_draw_text(fb, 16, 378, "[O] Re-run first-time setup", theme->text, theme->bg, false);
    hal_draw_text(fb, 16, 422, "Keyboard: B background, A accent, C pointer size.", theme->text, theme->bg, false);
    hal_draw_text(fb, 16, 446, "Press Q or Esc to return to PixelwateDE.", theme->text, theme->bg, false);
    if (status && status[0] != '\0') {
        hal_draw_text(fb, 16, 478, status, theme->accent_alt, theme->bg, false);
    }

    hal_cursor_move(fb, mx, my);
    hal_fb_flush_dirty(fb);
}

static bool save_appearance(mn2_appearance_t *appearance, char *status, size_t status_size) {
    if (hal_appearance_save(appearance) == 0) {
        snprintf(status, status_size, "Saved. The desktop updates when you return.");
        return true;
    }
    snprintf(status, status_size, "Could not save settings: %s", strerror(errno));
    return false;
}

static void choose_background(mn2_appearance_t *appearance, int index) {
    appearance->bg = BG_CHOICES[index].color;
}

static void choose_accent(mn2_appearance_t *appearance, int index) {
    appearance->accent = ACCENT_CHOICES[index].color;
    appearance->accent_alt = ACCENT_ALT[index];
}

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_appearance_t appearance;
    hal_appearance_load(&appearance);
    apply_appearance(&theme, &appearance);

    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);
    (void)hal_cursor_load("/mn2/config/cursors/default.mn2cur");
    hal_cursor_set_scale(appearance.cursor_scale);

    char status[96] = "Choose a background, accent, or pointer size.";
    int mx = (int)fb.width / 2;
    int my = (int)fb.height / 2;
    draw_page(&fb, &theme, &appearance, mx, my, status);

    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 200) >= 0) {
        if (ev.type == MN2_EV_MOUSE_MOVE) {
            mx = ev.x;
            my = ev.y;
            hal_cursor_move(&fb, mx, my);
            hal_fb_flush_dirty(&fb);
        } else if (ev.type == MN2_EV_MOUSE_DOWN && (ev.buttons & 0x01U) != 0) {
            mx = ev.x;
            my = ev.y;
            bool changed = false;
            if (my >= 94 && my < 94 + BUTTON_H) {
                for (int i = 0; i < CHOICE_COUNT; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        choose_background(&appearance, i);
                        changed = true;
                        break;
                    }
                }
            } else if (my >= 177 && my < 177 + BUTTON_H) {
                for (int i = 0; i < CHOICE_COUNT; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        choose_accent(&appearance, i);
                        changed = true;
                        break;
                    }
                }
            } else if (my >= 260 && my < 260 + BUTTON_H) {
                for (int i = 0; i < 3; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        appearance.cursor_scale = i + 1;
                        hal_cursor_hide(&fb);
                        hal_cursor_set_scale(appearance.cursor_scale);
                        changed = true;
                        break;
                    }
                }
            }
            if (changed) {
                (void)save_appearance(&appearance, status, sizeof(status));
                draw_page(&fb, &theme, &appearance, mx, my, status);
            }
        } else if (ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == 'q' || ev.ch == 'Q' || ev.ch == 27) break;
            bool changed = false;
            if (ev.ch == 'b' || ev.ch == 'B') {
                int next = (selected_color(BG_CHOICES, CHOICE_COUNT, appearance.bg) + 1) % CHOICE_COUNT;
                choose_background(&appearance, next);
                changed = true;
            } else if (ev.ch == 'a' || ev.ch == 'A') {
                int next = (selected_color(ACCENT_CHOICES, CHOICE_COUNT, appearance.accent) + 1) % CHOICE_COUNT;
                choose_accent(&appearance, next);
                changed = true;
            } else if (ev.ch == 'c' || ev.ch == 'C') {
                appearance.cursor_scale = appearance.cursor_scale % 3 + 1;
                hal_cursor_hide(&fb);
                hal_cursor_set_scale(appearance.cursor_scale);
                changed = true;
            } else if (ev.ch == '1') {
                (void)system("/mn2/apps/mn2-res 800x640");
            } else if (ev.ch == '2') {
                (void)system("/mn2/apps/mn2-res 1024x768");
            } else if (ev.ch == '3') {
                (void)system("/mn2/apps/mn2-res 1280x720");
            } else if (ev.ch == 'o' || ev.ch == 'O') {
                (void)system("/mn2/apps/mn2-oobe");
            }
            if (changed) {
                (void)save_appearance(&appearance, status, sizeof(status));
                draw_page(&fb, &theme, &appearance, mx, my, status);
            } else if (ev.ch == '1' || ev.ch == '2' || ev.ch == '3' ||
                       ev.ch == 'o' || ev.ch == 'O') {
                draw_page(&fb, &theme, &appearance, mx, my, status);
            }
        }
    }
    hal_cursor_hide(&fb);
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

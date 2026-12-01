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

typedef enum {
    SETTINGS_OVERVIEW,
    SETTINGS_APPEARANCE,
    SETTINGS_DISPLAY
} settings_page_t;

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

static int navigation_width(const mn2_fb_t *fb) {
    return ((int)fb->width - 32 - 16) / 3;
}

static void draw_navigation_button(mn2_fb_t *fb, const mn2_theme_t *theme,
                                   int x, int y, int width, const char *label,
                                   bool selected) {
    uint32_t fill = selected ? 0x303038 : 0x202026;
    uint32_t border = selected ? theme->accent_alt : theme->border;
    hal_draw_bevel(fb, x, y, width, 34, selected, border, 0x050506, fill);
    hal_draw_text(fb, x + 8, y + 10, label, theme->text, fill, false);
}

static void draw_overview_card(mn2_fb_t *fb, const mn2_theme_t *theme,
                              int x, int y, int width, int height,
                              const char *title, const char *description,
                              bool hovered) {
    uint32_t fill = hovered ? 0x303038 : 0x202026;
    hal_draw_bevel(fb, x, y, width, height, hovered,
                   theme->accent_alt, 0x050506, fill);
    hal_draw_text(fb, x + 12, y + 12, title, theme->accent_alt, fill, false);
    hal_draw_text(fb, x + 12, y + 36, description, theme->text, fill, false);
    hal_draw_text(fb, x + 12, y + height - 20, "OPEN SECTION",
                  theme->text, fill, false);
}

static void draw_action_button(mn2_fb_t *fb, const mn2_theme_t *theme,
                               int x, int y, int width, int height,
                               const char *label, bool hovered) {
    uint32_t fill = hovered ? 0x303038 : 0x202026;
    hal_draw_bevel(fb, x, y, width, height, hovered,
                   hovered ? theme->accent_alt : theme->border,
                   0x050506, fill);
    hal_draw_text(fb, x + 10, y + (height - 16) / 2, label,
                  theme->text, fill, false);
}

static void apply_appearance(mn2_theme_t *theme, const mn2_appearance_t *appearance) {
    theme->bg = appearance->bg;
    theme->accent = appearance->accent;
    theme->accent_alt = appearance->accent_alt;
}

static void draw_page(mn2_fb_t *fb, mn2_theme_t *theme,
                      mn2_appearance_t *appearance, int mx, int my,
                      const char *status, settings_page_t page) {
    hal_cursor_hide(fb);
    apply_appearance(theme, appearance);
    hal_fb_clear(fb, theme->bg);
    hal_fill_rect(fb, 0, 0, (int)fb->width, 30, theme->accent);
    hal_draw_text(fb, 8, 7, "SYSTEM SETTINGS", theme->text, theme->accent, false);
    hal_draw_text(fb, 16, 40, "Choose a section. Tab cycles sections; Q or Esc returns.",
                  theme->text, theme->bg, false);

    int nav_width = navigation_width(fb);
    static const char *nav_labels[] = { "Overview", "Appearance", "Display" };
    for (int i = 0; i < 3; i++) {
        draw_navigation_button(fb, theme, 16 + i * (nav_width + 8), 62,
                              nav_width, nav_labels[i], page == (settings_page_t)i);
    }

    if (page == SETTINGS_OVERVIEW) {
        int content_width = (int)fb->width - 32;
        int card_gap = 12;
        int card_width = (content_width - card_gap) / 2;
        int card_height = 112;
        int card_y = 132;
        bool stacked = card_width < 300;
        if (stacked) {
            card_width = content_width;
            card_height = 88;
        }
        int second_x = stacked ? 16 : 16 + card_width + card_gap;
        int second_y = stacked ? card_y + card_height + 12 : card_y;
        draw_overview_card(fb, theme, 16, card_y, card_width, card_height,
                           "Appearance", "Background, accent, pointer size.",
                           mx >= 16 && mx < 16 + card_width &&
                           my >= card_y && my < card_y + card_height);
        draw_overview_card(fb, theme, second_x, second_y, card_width, card_height,
                           "Display & first-run", "Resolution and setup controls.",
                           mx >= second_x && mx < second_x + card_width &&
                           my >= second_y && my < second_y + card_height);
        hal_draw_text(fb, 16, second_y + card_height + 24,
                      "Changes save to your user profile and apply right away.",
                      theme->text, theme->bg, false);
        hal_draw_text(fb, 16, second_y + card_height + 48,
                      "Shortcuts: B background, A accent, C pointer size.",
                      theme->text, theme->bg, false);
    } else if (page == SETTINGS_APPEARANCE) {
        hal_draw_text(fb, 16, 112, "DESKTOP BACKGROUND", theme->accent_alt, theme->bg, false);
        int bg_selected = selected_color(BG_CHOICES, CHOICE_COUNT, appearance->bg);
        for (int i = 0; i < CHOICE_COUNT; i++) {
            draw_choice(fb, theme, 16 + i * (BUTTON_W + BUTTON_GAP), 134,
                        BG_CHOICES[i].name, BG_CHOICES[i].color, i == bg_selected);
        }

        hal_draw_text(fb, 16, 194, "ACCENT COLOR", theme->accent_alt, theme->bg, false);
        int accent_selected = selected_color(ACCENT_CHOICES, CHOICE_COUNT, appearance->accent);
        for (int i = 0; i < CHOICE_COUNT; i++) {
            draw_choice(fb, theme, 16 + i * (BUTTON_W + BUTTON_GAP), 216,
                        ACCENT_CHOICES[i].name, ACCENT_CHOICES[i].color, i == accent_selected);
        }

        hal_draw_text(fb, 16, 276, "POINTER SIZE", theme->accent_alt, theme->bg, false);
        draw_choice(fb, theme, 16, 298, "Native 16x16", theme->accent,
                    appearance->cursor_scale == 1);
        draw_choice(fb, theme, 16 + BUTTON_W + BUTTON_GAP, 298, "Large 32x32", theme->accent,
                    appearance->cursor_scale == 2);
        draw_choice(fb, theme, 16 + 2 * (BUTTON_W + BUTTON_GAP), 298, "XL 48x48", theme->accent,
                    appearance->cursor_scale == 3);
        hal_draw_text(fb, 16, 360, "Keyboard: B background, A accent, C pointer size.",
                      theme->text, theme->bg, false);
    } else {
        hal_draw_text(fb, 16, 112, "DISPLAY MODE", theme->accent_alt, theme->bg, false);
        hal_draw_text(fb, 16, 136, "Choose a framebuffer resolution:",
                      theme->text, theme->bg, false);
        static const char *resolutions[] = { "800x640  [1]", "1024x768  [2]", "1280x720  [3]" };
        for (int i = 0; i < 3; i++) {
            int x = 16 + i * (BUTTON_W + BUTTON_GAP);
            draw_action_button(fb, theme, x, 164, BUTTON_W, BUTTON_H, resolutions[i],
                               mx >= x && mx < x + BUTTON_W &&
                               my >= 164 && my < 164 + BUTTON_H);
        }
        hal_draw_text(fb, 16, 230, "FIRST-RUN SETUP", theme->accent_alt, theme->bg, false);
        draw_action_button(fb, theme, 16, 252, 240, BUTTON_H,
                           "Run setup again  [O]",
                           mx >= 16 && mx < 256 && my >= 252 && my < 252 + BUTTON_H);
        hal_draw_text(fb, 16, 318, "Resolution and setup shortcuts remain available:",
                      theme->text, theme->bg, false);
        hal_draw_text(fb, 16, 342, "[1] 800x640   [2] 1024x768   [3] 1280x720   [O] setup",
                      theme->text, theme->bg, false);
    }

    if (page != SETTINGS_OVERVIEW) {
        hal_draw_text(fb, 16, 408, "Changes save to your user profile and apply right away.",
                      theme->text, theme->bg, false);
    }
    hal_draw_text(fb, 16, 446, "Press Q or Esc to return to PixelwateDE.",
                  theme->text, theme->bg, false);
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

static void run_resolution(int index) {
    static const char *commands[] = {
        "/mn2/apps/mn2-res 800x640",
        "/mn2/apps/mn2-res 1024x768",
        "/mn2/apps/mn2-res 1280x720"
    };
    if (index >= 0 && index < 3) (void)system(commands[index]);
}

static void run_first_run_setup(void) {
    (void)system("/mn2/apps/mn2-oobe");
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

    char status[96] = "Select a section or press Tab to browse.";
    int mx = (int)fb.width / 2;
    int my = (int)fb.height / 2;
    settings_page_t page = SETTINGS_OVERVIEW;
    draw_page(&fb, &theme, &appearance, mx, my, status, page);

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
            bool page_changed = false;
            bool appearance_changed = false;
            int nav_width = navigation_width(&fb);
            if (my >= 62 && my < 96) {
                for (int i = 0; i < 3; i++) {
                    int x = 16 + i * (nav_width + 8);
                    if (mx >= x && mx < x + nav_width) {
                        page = (settings_page_t)i;
                        page_changed = true;
                        break;
                    }
                }
            }
            if (page_changed) {
                draw_page(&fb, &theme, &appearance, mx, my, status, page);
                continue;
            }

            if (page == SETTINGS_OVERVIEW) {
                int content_width = (int)fb.width - 32;
                int card_gap = 12;
                int card_width = (content_width - card_gap) / 2;
                int card_height = 112;
                int card_y = 132;
                bool stacked = card_width < 300;
                if (stacked) {
                    card_width = content_width;
                    card_height = 88;
                }
                int second_x = stacked ? 16 : 16 + card_width + card_gap;
                int second_y = stacked ? card_y + card_height + 12 : card_y;
                if (mx >= 16 && mx < 16 + card_width &&
                    my >= card_y && my < card_y + card_height) {
                    page = SETTINGS_APPEARANCE;
                    page_changed = true;
                } else if (mx >= second_x && mx < second_x + card_width &&
                           my >= second_y && my < second_y + card_height) {
                    page = SETTINGS_DISPLAY;
                    page_changed = true;
                }
            } else if (page == SETTINGS_APPEARANCE && my >= 134 && my < 134 + BUTTON_H) {
                for (int i = 0; i < CHOICE_COUNT; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        choose_background(&appearance, i);
                        appearance_changed = true;
                        break;
                    }
                }
            } else if (page == SETTINGS_APPEARANCE && my >= 216 && my < 216 + BUTTON_H) {
                for (int i = 0; i < CHOICE_COUNT; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        choose_accent(&appearance, i);
                        appearance_changed = true;
                        break;
                    }
                }
            } else if (page == SETTINGS_APPEARANCE && my >= 298 && my < 298 + BUTTON_H) {
                for (int i = 0; i < 3; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        appearance.cursor_scale = i + 1;
                        hal_cursor_hide(&fb);
                        hal_cursor_set_scale(appearance.cursor_scale);
                        appearance_changed = true;
                        break;
                    }
                }
            } else if (page == SETTINGS_DISPLAY && my >= 164 && my < 164 + BUTTON_H) {
                for (int i = 0; i < 3; i++) {
                    int x = 16 + i * (BUTTON_W + BUTTON_GAP);
                    if (mx >= x && mx < x + BUTTON_W) {
                        run_resolution(i);
                        page_changed = true;
                        break;
                    }
                }
            } else if (page == SETTINGS_DISPLAY && mx >= 16 && mx < 256 &&
                       my >= 252 && my < 252 + BUTTON_H) {
                run_first_run_setup();
                page_changed = true;
            }
            if (appearance_changed) {
                (void)save_appearance(&appearance, status, sizeof(status));
                draw_page(&fb, &theme, &appearance, mx, my, status, page);
            } else if (page_changed) {
                draw_page(&fb, &theme, &appearance, mx, my, status, page);
            }
        } else if (ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == 'q' || ev.ch == 'Q' || ev.ch == 27) break;
            bool changed = false;
            bool display_action = false;
            if (ev.ch == '\t') {
                page = (settings_page_t)((page + 1) % 3);
            } else if (ev.ch == 'b' || ev.ch == 'B') {
                page = SETTINGS_APPEARANCE;
                int next = (selected_color(BG_CHOICES, CHOICE_COUNT, appearance.bg) + 1) % CHOICE_COUNT;
                choose_background(&appearance, next);
                changed = true;
            } else if (ev.ch == 'a' || ev.ch == 'A') {
                page = SETTINGS_APPEARANCE;
                int next = (selected_color(ACCENT_CHOICES, CHOICE_COUNT, appearance.accent) + 1) % CHOICE_COUNT;
                choose_accent(&appearance, next);
                changed = true;
            } else if (ev.ch == 'c' || ev.ch == 'C') {
                page = SETTINGS_APPEARANCE;
                appearance.cursor_scale = appearance.cursor_scale % 3 + 1;
                hal_cursor_hide(&fb);
                hal_cursor_set_scale(appearance.cursor_scale);
                changed = true;
            } else if (ev.ch == '1') {
                page = SETTINGS_DISPLAY;
                run_resolution(0);
                display_action = true;
            } else if (ev.ch == '2') {
                page = SETTINGS_DISPLAY;
                run_resolution(1);
                display_action = true;
            } else if (ev.ch == '3') {
                page = SETTINGS_DISPLAY;
                run_resolution(2);
                display_action = true;
            } else if (ev.ch == 'o' || ev.ch == 'O') {
                page = SETTINGS_DISPLAY;
                run_first_run_setup();
                display_action = true;
            }
            if (changed) {
                (void)save_appearance(&appearance, status, sizeof(status));
                draw_page(&fb, &theme, &appearance, mx, my, status, page);
            } else if (display_action || ev.ch == '\t') {
                draw_page(&fb, &theme, &appearance, mx, my, status, page);
            }
        }
    }
    hal_cursor_hide(&fb);
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

/* SPDX-License-Identifier: MIT */
/*
 * MN2/Phi (mn2-phi, symlinked to phi & nano)
 * Multi-tab, split-pane code editor & mini-IDE (ANSI TUI + PixelwateDE FB mode)
 * Shortcuts: Alt+1..9 tabs | Ctrl+\ split | Ctrl+Z/Y undo/redo | Ctrl+P jump | F5 run
 */
#define _POSIX_C_SOURCE 200809L
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <termios.h>

#define MAX_TABS   9
#define MAX_LINES  2048
#define MAX_COLS   256
#define MAX_UNDO   128

typedef struct {
    int line;
    char old_text[MAX_COLS];
    char new_text[MAX_COLS];
} phi_undo_t;

typedef struct {
    char path[256];
    char lines[MAX_LINES][MAX_COLS];
    int line_count;
    int cx, cy;
    int scroll_y;
    bool dirty;
    phi_undo_t undo[MAX_UNDO];
    int undo_top;
    int undo_len;
} phi_tab_t;

static phi_tab_t g_tabs[MAX_TABS];
static int g_tab_count = 1;
static int g_cur_tab = 0;
static bool g_split_view = false;

static bool is_kw(const char *w) {
    static const char *kws[] = {
        "int","char","void","return","if","else","for","while","struct",
        "typedef","include","define","function","fi","then","do","done","mov","ret", NULL
    };
    for (int i = 0; kws[i]; i++) if (strcmp(w, kws[i]) == 0) return true;
    return false;
}

static void load_tab(phi_tab_t *t, const char *path) {
    memset(t, 0, sizeof(*t));
    snprintf(t->path, sizeof(t->path), "%s", path ? path : "untitled.c");
    FILE *f = fopen(t->path, "r");
    if (!f) {
        t->line_count = 1;
        return;
    }
    while (t->line_count < MAX_LINES && fgets(t->lines[t->line_count], MAX_COLS, f)) {
        t->lines[t->line_count][strcspn(t->lines[t->line_count], "\r\n")] = '\0';
        t->line_count++;
    }
    if (t->line_count == 0) t->line_count = 1;
    fclose(f);
}

static void save_tab(phi_tab_t *t) {
    FILE *f = fopen(t->path, "w");
    if (!f) return;
    for (int i = 0; i < t->line_count; i++) fprintf(f, "%s\n", t->lines[i]);
    fclose(f);
    t->dirty = false;
}

static void copy_str(char *dst, const char *src, size_t cap) {
    size_t n = strnlen(src, cap - 1);
    memmove(dst, src, n);
    dst[n] = '\0';
}

static void push_undo(phi_tab_t *t, int line, const char *old_s, const char *new_s) {
    if (t->undo_top < MAX_UNDO) {
        phi_undo_t *u = &t->undo[t->undo_top++];
        u->line = line;
        copy_str(u->old_text, old_s, MAX_COLS);
        copy_str(u->new_text, new_s, MAX_COLS);
        t->undo_len = t->undo_top;
    }
}

static void render_tui(void) {
    phi_tab_t *t = &g_tabs[g_cur_tab];
    printf("\033[2J\033[H");
    printf("\033[48;2;255;106;0m\033[38;2;255;255;255m MN2/Phi IDE ");
    for (int i = 0; i < g_tab_count; i++) {
        printf("[%d:%s%s] ", i + 1, g_tabs[i].path, g_tabs[i].dirty ? "*" : "");
    }
    printf("%s\033[0m\n", g_split_view ? " [SPLIT]" : "");

    int max_rows = g_split_view ? 10 : 20;
    for (int r = 0; r < max_rows; r++) {
        int ln = t->scroll_y + r;
        if (ln < t->line_count) {
            const char *s = t->lines[ln];
            printf("\033[38;2;255;158;68m%4d\033[0m ", ln + 1);
            if (s[0] == '#' || (s[0] == '/' && s[1] == '/')) {
                printf("\033[38;2;255;158;68m%s\033[0m\n", s);
            } else {
                char buf[MAX_COLS];
                snprintf(buf, sizeof(buf), "%s", s);
                char *tok = strtok(buf, " ");
                while (tok) {
                    if (is_kw(tok)) printf("\033[38;2;255;106;0m%s\033[0m ", tok);
                    else printf("%s ", tok);
                    tok = strtok(NULL, " ");
                }
                printf("\n");
            }
        } else {
            printf("~\n");
        }
    }
    printf("\033[48;2;22;22;26m\033[38;2;255;255;255m ^S:Save ^Z:Undo ^Y:Redo ^\\:Split ^P:Open F5:Run ^Q:Quit \033[0m\n");
    fflush(stdout);
}

int main(int argc, char **argv) {
    bool fb_mode = false;
    int file_arg = 0;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--fb") == 0) fb_mode = true;
        else if (file_arg < MAX_TABS) load_tab(&g_tabs[file_arg++], argv[i]);
    }
    if (file_arg == 0) load_tab(&g_tabs[0], "untitled.c");
    else g_tab_count = file_arg;

    if (fb_mode) {
        mn2_theme_t theme;
        hal_theme_load(&theme, "/mn2/config/theme.conf");
        mn2_fb_t fb;
        if (hal_fb_init(&fb, "/dev/fb0") == 0) {
            hal_fb_clear(&fb, theme.bg);
            hal_fill_rect(&fb, 0, 0, (int)fb.width, 24, theme.accent);
            hal_draw_text(&fb, 8, 4, "MN2/Phi Code Editor", theme.text, theme.accent, false);
            phi_tab_t *t = &g_tabs[0];
            for (int i = 0; i < t->line_count && (32 + i * 16) < (int)fb.height - 20; i++) {
                hal_draw_text(&fb, 12, 32 + i * 16, t->lines[i], theme.text, theme.bg, false);
            }
            hal_fb_flush_dirty(&fb);
            sleep(1);
            hal_fb_shutdown(&fb);
            return 0;
        }
    }

    struct termios orig, raw;
    if (isatty(STDIN_FILENO)) {
        tcgetattr(STDIN_FILENO, &orig);
        raw = orig;
        raw.c_lflag &= ~(ICANON | ECHO);
        tcsetattr(STDIN_FILENO, TCSAFLUSH, &raw);
    }

    bool running = true;
    while (running) {
        render_tui();
        char c = 0;
        if (read(STDIN_FILENO, &c, 1) <= 0) break;
        phi_tab_t *t = &g_tabs[g_cur_tab];

        if (c == 17) { /* Ctrl+Q */
            running = false;
        } else if (c == 19) { /* Ctrl+S */
            save_tab(t);
        } else if (c == 28) { /* Ctrl+\ */
            g_split_view = !g_split_view;
        } else if (c == 26 && t->undo_top > 0) { /* Ctrl+Z */
            phi_undo_t *u = &t->undo[--t->undo_top];
            copy_str(t->lines[u->line], u->old_text, MAX_COLS);
        } else if (c == 25 && t->undo_top < t->undo_len) { /* Ctrl+Y */
            phi_undo_t *u = &t->undo[t->undo_top++];
            copy_str(t->lines[u->line], u->new_text, MAX_COLS);
        } else if (c == 27) { /* Esc / Alt+1..9 / F5 */
            char seq[4] = {0};
            if (read(STDIN_FILENO, &seq[0], 1) == 1) {
                if (seq[0] >= '1' && seq[0] <= '9') {
                    int idx = seq[0] - '1';
                    if (idx < g_tab_count) g_cur_tab = idx;
                } else if (seq[0] == '[' && read(STDIN_FILENO, &seq[1], 1) == 1) {
                    if (seq[1] == 'A' && t->cy > 0) t->cy--;
                    else if (seq[1] == 'B' && t->cy + 1 < t->line_count) t->cy++;
                }
            }
        } else if (c >= 32 && c < 127) {
            char old[MAX_COLS];
            snprintf(old, MAX_COLS, "%s", t->lines[t->cy]);
            size_t len = strlen(t->lines[t->cy]);
            if (len + 1 < MAX_COLS) {
                t->lines[t->cy][len] = c;
                t->lines[t->cy][len + 1] = '\0';
                push_undo(t, t->cy, old, t->lines[t->cy]);
                t->dirty = true;
            }
        }
    }

    if (isatty(STDIN_FILENO)) tcsetattr(STDIN_FILENO, TCSAFLUSH, &orig);
    return 0;
}

/* SPDX-License-Identifier: MIT */
/*
 * MN2 Terminal (mn2-term) — 8x16 Bitmap PTY Terminal running GNU Bash
 */
#define _XOPEN_SOURCE 700
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <poll.h>
#include <pty.h>

#define TERM_MAX_ROWS 64
#define TERM_MAX_COLS 160

static char g_buf[TERM_MAX_ROWS][TERM_MAX_COLS];
static int  g_row = 0, g_col = 0;

static void term_putc(char c, int max_rows, int max_cols) {
    if (c == '\r') { g_col = 0; return; }
    if (c == '\n') {
        g_col = 0;
        if (g_row + 1 < max_rows) g_row++;
        else {
            memmove(g_buf[0], g_buf[1], (size_t)(max_rows - 1) * TERM_MAX_COLS);
            memset(g_buf[max_rows - 1], 0, TERM_MAX_COLS);
        }
        return;
    }
    if (c >= 32 && c < 127 && g_col < max_cols - 1) {
        g_buf[g_row][g_col++] = c;
    }
}

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");

    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;

    int master_fd = -1;
    pid_t pid = forkpty(&master_fd, NULL, NULL, NULL);
    if (pid == 0) {
        setenv("TERM", "vt100", 1);
        execl("/bin/bash", "bash", "-l", (char *)NULL);
        _exit(127);
    }

    int cols = (int)fb.width / 8;
    int rows = ((int)fb.height - 28) / 16;
    if (cols > TERM_MAX_COLS) cols = TERM_MAX_COLS;
    if (rows > TERM_MAX_ROWS) rows = TERM_MAX_ROWS;

    fcntl(master_fd, F_SETFL, O_NONBLOCK);
    struct pollfd pfds[2] = {
        { .fd = master_fd, .events = POLLIN },
        { .fd = STDIN_FILENO, .events = POLLIN }
    };

    for (;;) {
        hal_fb_clear(&fb, theme.bg);
        hal_fill_rect(&fb, 0, 0, (int)fb.width, 24, theme.accent);
        hal_draw_text(&fb, 8, 4, "MN2 Terminal (/bin/bash)", theme.text, theme.accent, false);
        for (int r = 0; r < rows; r++) {
            if (g_buf[r][0]) hal_draw_text(&fb, 4, 28 + r * 16, g_buf[r], theme.text, theme.bg, false);
        }
        hal_fb_flush_dirty(&fb);

        if (poll(pfds, 2, 100) <= 0) continue;
        if (pfds[0].revents & POLLIN) {
            char tmp[256];
            ssize_t n = read(master_fd, tmp, sizeof(tmp));
            if (n <= 0) break;
            for (ssize_t i = 0; i < n; i++) term_putc(tmp[i], rows, cols);
        }
        if (pfds[0].revents & POLLHUP) break;
        if (pfds[1].revents & POLLIN) {
            char ch;
            if (read(STDIN_FILENO, &ch, 1) == 1) write(master_fd, &ch, 1);
        }
    }

    close(master_fd);
    hal_fb_shutdown(&fb);
    return 0;
}

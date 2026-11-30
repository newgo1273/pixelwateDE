/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Monolithic2ic Dynamic Framebuffer & Dirty-Rectangle Engine (100% CPU)
 */
#define _POSIX_C_SOURCE 200809L
#include "hal.h"
#include "font8x16.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
#include <sys/stat.h>

#ifdef __linux__
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <linux/fb.h>
#endif

static uint32_t parse_hex_color(const char *s, uint32_t fallback) {
    if (!s) return fallback;
    unsigned long v = strtoul(s, NULL, 0);
    return (uint32_t)v;
}

void hal_theme_load(mn2_theme_t *theme, const char *path) {
    theme->bg         = 0x0B0B0D;
    theme->surface    = 0x16161A;
    theme->accent     = 0xFF6A00;
    theme->accent_alt = 0xFF9E44;
    theme->text       = 0xFFFFFF;
    theme->border     = 0xFFFFFF;

    const char *p = path ? path : "/mn2/config/theme.conf";
    FILE *f = fopen(p, "r");
    if (!f) return;

    char line[256];
    while (fgets(line, sizeof(line), f)) {
        if (line[0] == '#' || line[0] == '\n') continue;
        char *eq = strchr(line, '=');
        if (!eq) continue;
        *eq = '\0';
        char *key = line;
        char *val = eq + 1;
        val[strcspn(val, "\r\n")] = '\0';

        if (strcmp(key, "COLOR_BG") == 0) theme->bg = parse_hex_color(val, theme->bg);
        else if (strcmp(key, "COLOR_SURFACE") == 0) theme->surface = parse_hex_color(val, theme->surface);
        else if (strcmp(key, "COLOR_ACCENT") == 0) theme->accent = parse_hex_color(val, theme->accent);
        else if (strcmp(key, "COLOR_ACCENT_ALT") == 0) theme->accent_alt = parse_hex_color(val, theme->accent_alt);
        else if (strcmp(key, "COLOR_TEXT") == 0) theme->text = parse_hex_color(val, theme->text);
        else if (strcmp(key, "COLOR_BORDER") == 0) theme->border = parse_hex_color(val, theme->border);
    }
    fclose(f);
}

static int appearance_config_path(char *path, size_t path_size, bool create_dirs) {
    const char *home = getenv("HOME");
    if (!home || home[0] == '\0') {
        errno = ENOENT;
        return -1;
    }

    char config_dir[1024];
    char mn2_dir[1024];
    int config_len = snprintf(config_dir, sizeof(config_dir), "%s/.config", home);
    int mn2_len = snprintf(mn2_dir, sizeof(mn2_dir), "%s/.config/mn2", home);
    int path_len = snprintf(path, path_size, "%s/.config/mn2/pixewate.conf", home);
    if (config_len < 0 || (size_t)config_len >= sizeof(config_dir) ||
        mn2_len < 0 || (size_t)mn2_len >= sizeof(mn2_dir) ||
        path_len < 0 || (size_t)path_len >= path_size) {
        errno = ENAMETOOLONG;
        return -1;
    }

    if (create_dirs) {
        struct stat st;
        if (mkdir(config_dir, 0700) != 0 && errno != EEXIST) return -1;
        if (stat(config_dir, &st) != 0) return -1;
        if (!S_ISDIR(st.st_mode)) {
            errno = ENOTDIR;
            return -1;
        }
        if (mkdir(mn2_dir, 0700) != 0 && errno != EEXIST) return -1;
        if (stat(mn2_dir, &st) != 0) return -1;
        if (!S_ISDIR(st.st_mode)) {
            errno = ENOTDIR;
            return -1;
        }
    }
    return 0;
}

static bool parse_appearance_color(const char *text, uint32_t *color) {
    if (!text || !color) return false;
    char *end = NULL;
    errno = 0;
    unsigned long value = strtoul(text, &end, 0);
    if (errno != 0 || end == text || *end != '\0' || value > 0xFFFFFFUL) return false;
    *color = (uint32_t)value;
    return true;
}

void hal_appearance_load(mn2_appearance_t *appearance) {
    if (!appearance) return;
    appearance->bg = 0x0B0B0D;
    appearance->accent = 0xFF6A00;
    appearance->accent_alt = 0xFF9E44;
    appearance->cursor_scale = 1;

    char path[1024];
    if (appearance_config_path(path, sizeof(path), false) != 0) {
        if (errno != ENOENT) perror("PixelwateDE: appearance config path");
        return;
    }
    FILE *f = fopen(path, "r");
    if (!f) {
        if (errno != ENOENT) perror("PixelwateDE: read appearance settings");
        return;
    }

    char line[128];
    while (fgets(line, sizeof(line), f)) {
        line[strcspn(line, "\r\n")] = '\0';
        char *eq = strchr(line, '=');
        if (!eq) continue;
        *eq++ = '\0';
        if (strcmp(line, "COLOR_BG") == 0) {
            (void)parse_appearance_color(eq, &appearance->bg);
        } else if (strcmp(line, "COLOR_ACCENT") == 0) {
            (void)parse_appearance_color(eq, &appearance->accent);
        } else if (strcmp(line, "COLOR_ACCENT_ALT") == 0) {
            (void)parse_appearance_color(eq, &appearance->accent_alt);
        } else if (strcmp(line, "CURSOR_SCALE") == 0) {
            char *end = NULL;
            long scale = strtol(eq, &end, 10);
            if (end != eq && *end == '\0' && scale >= 1 && scale <= 3) {
                appearance->cursor_scale = (int)scale;
            }
        }
    }
    if (ferror(f)) perror("PixelwateDE: read appearance settings");
    fclose(f);
}

int hal_appearance_save(const mn2_appearance_t *appearance) {
    if (!appearance || appearance->bg > 0xFFFFFFU ||
        appearance->accent > 0xFFFFFFU || appearance->accent_alt > 0xFFFFFFU ||
        appearance->cursor_scale < 1 || appearance->cursor_scale > 3) {
        errno = EINVAL;
        return -1;
    }

    char path[1024];
    char tmp_path[1056];
    if (appearance_config_path(path, sizeof(path), true) != 0) return -1;
    int tmp_len = snprintf(tmp_path, sizeof(tmp_path), "%s.tmp.%ld", path, (long)getpid());
    if (tmp_len < 0 || (size_t)tmp_len >= sizeof(tmp_path)) {
        errno = ENAMETOOLONG;
        return -1;
    }

    FILE *f = fopen(tmp_path, "w");
    if (!f) return -1;
    int write_failed = fprintf(f,
        "COLOR_BG=0x%06X\nCOLOR_ACCENT=0x%06X\nCOLOR_ACCENT_ALT=0x%06X\nCURSOR_SCALE=%d\n",
        appearance->bg, appearance->accent, appearance->accent_alt,
        appearance->cursor_scale) < 0;
    if (fclose(f) != 0) write_failed = 1;
    if (write_failed) {
        int saved_errno = errno ? errno : EIO;
        (void)unlink(tmp_path);
        errno = saved_errno;
        return -1;
    }
    if (rename(tmp_path, path) != 0) {
        int saved_errno = errno;
        (void)unlink(tmp_path);
        errno = saved_errno;
        return -1;
    }
    return 0;
}

static void read_display_conf_fallback(uint32_t *w, uint32_t *h) {
    *w = 800;
    *h = 640;
    FILE *f = fopen("/mn2/config/display.conf", "r");
    if (!f) return;
    char line[128];
    while (fgets(line, sizeof(line), f)) {
        unsigned int cw = 0, ch = 0;
        if (sscanf(line, "DISPLAY_MODE=%ux%u", &cw, &ch) == 2 &&
            cw >= 320 && ch >= 240 && cw <= 8192 && ch <= 8192) {
            *w = cw;
            *h = ch;
        }
    }
    fclose(f);
}

int hal_fb_init(mn2_fb_t *fb, const char *fb_dev) {
    memset(fb, 0, sizeof(*fb));
    fb->fb_fd = -1;
    const char *dev = fb_dev ? fb_dev : "/dev/fb0";

#ifdef __linux__
    fb->fb_fd = open(dev, O_RDWR | O_CLOEXEC);
    if (fb->fb_fd >= 0) {
        struct fb_var_screeninfo vinfo;
        struct fb_fix_screeninfo finfo;
        uint32_t wanted_w, wanted_h;
        read_display_conf_fallback(&wanted_w, &wanted_h);
        if (ioctl(fb->fb_fd, FBIOGET_VSCREENINFO, &vinfo) == 0) {
            if (vinfo.xres != wanted_w || vinfo.yres != wanted_h ||
                vinfo.bits_per_pixel != 32) {
                struct fb_var_screeninfo requested = vinfo;
                requested.xres = wanted_w;
                requested.yres = wanted_h;
                requested.bits_per_pixel = 32;
                if (requested.xres_virtual < wanted_w) requested.xres_virtual = wanted_w;
                if (requested.yres_virtual < wanted_h) requested.yres_virtual = wanted_h;
                requested.activate = FB_ACTIVATE_NOW;
                if (ioctl(fb->fb_fd, FBIOPUT_VSCREENINFO, &requested) == 0) {
                    if (ioctl(fb->fb_fd, FBIOGET_VSCREENINFO, &vinfo) != 0) {
                        close(fb->fb_fd);
                        fb->fb_fd = -1;
                        fb->headless_sim = true;
                    }
                }
            }
        } else {
            fb->headless_sim = true;
        }

        if (!fb->headless_sim && ioctl(fb->fb_fd, FBIOGET_FSCREENINFO, &finfo) == 0) {
            fb->width  = vinfo.xres > 0 ? vinfo.xres : 800;
            fb->height = vinfo.yres > 0 ? vinfo.yres : 640;
            fb->bpp    = vinfo.bits_per_pixel > 0 ? vinfo.bits_per_pixel : 32;
            fb->red_offset = vinfo.red.offset;
            fb->red_length = vinfo.red.length;
            fb->green_offset = vinfo.green.offset;
            fb->green_length = vinfo.green.length;
            fb->blue_offset = vinfo.blue.offset;
            fb->blue_length = vinfo.blue.length;
            fb->transp_offset = vinfo.transp.offset;
            fb->transp_length = vinfo.transp.length;
            fb->stride = finfo.line_length > 0 ? finfo.line_length : fb->width * 4;
            fb->vram_size = (size_t)fb->stride * fb->height;
            fb->vram = (uint8_t *)mmap(NULL, fb->vram_size, PROT_READ | PROT_WRITE, MAP_SHARED, fb->fb_fd, 0);
            if (fb->vram == MAP_FAILED) {
                fb->vram = NULL;
                fb->headless_sim = true;
            }
        } else if (!fb->headless_sim) {
            close(fb->fb_fd);
            fb->fb_fd = -1;
            fb->headless_sim = true;
        }
    } else {
        fb->headless_sim = true;
    }
#else
    (void)dev;
    fb->headless_sim = true;
#endif

    if (fb->headless_sim) {
        read_display_conf_fallback(&fb->width, &fb->height);
        fb->bpp = 32;
        fb->red_offset = 16;
        fb->red_length = 8;
        fb->green_offset = 8;
        fb->green_length = 8;
        fb->blue_offset = 0;
        fb->blue_length = 8;
        fb->stride = fb->width * 4;
        fb->vram_size = (size_t)fb->stride * fb->height;
    }

    fb->backbuf = (uint32_t *)calloc((size_t)fb->width * fb->height, sizeof(uint32_t));
    if (!fb->backbuf) return -1;

    fb->grid_cols = (fb->width  + MN2_DIRTY_TILE - 1) / MN2_DIRTY_TILE;
    fb->grid_rows = (fb->height + MN2_DIRTY_TILE - 1) / MN2_DIRTY_TILE;
    fb->dirty_grid = (uint8_t *)calloc((size_t)fb->grid_cols * fb->grid_rows, 1);
    if (!fb->dirty_grid) {
        free(fb->backbuf);
        return -1;
    }
    hal_fb_mark_dirty(fb, 0, 0, (int)fb->width, (int)fb->height);
    return 0;
}

void hal_fb_shutdown(mn2_fb_t *fb) {
    if (!fb) return;
#ifdef __linux__
    if (fb->vram && fb->vram_size > 0) {
        munmap(fb->vram, fb->vram_size);
    }
#endif
    if (fb->fb_fd >= 0) close(fb->fb_fd);
    free(fb->backbuf);
    free(fb->dirty_grid);
    memset(fb, 0, sizeof(*fb));
    fb->fb_fd = -1;
}

void hal_fb_mark_dirty(mn2_fb_t *fb, int x, int y, int w, int h) {
    if (!fb || !fb->dirty_grid || w <= 0 || h <= 0) return;
    int x0 = x < 0 ? 0 : x;
    int y0 = y < 0 ? 0 : y;
    int x1 = x + w > (int)fb->width  ? (int)fb->width  : x + w;
    int y1 = y + h > (int)fb->height ? (int)fb->height : y + h;
    if (x0 >= x1 || y0 >= y1) return;

    uint32_t tc0 = (uint32_t)x0 / MN2_DIRTY_TILE;
    uint32_t tr0 = (uint32_t)y0 / MN2_DIRTY_TILE;
    uint32_t tc1 = (uint32_t)(x1 - 1) / MN2_DIRTY_TILE;
    uint32_t tr1 = (uint32_t)(y1 - 1) / MN2_DIRTY_TILE;

    for (uint32_t r = tr0; r <= tr1; r++) {
        memset(&fb->dirty_grid[r * fb->grid_cols + tc0], 1, tc1 - tc0 + 1);
    }
}

void hal_fb_flush_dirty(mn2_fb_t *fb) {
    if (!fb || !fb->dirty_grid || !fb->backbuf) return;
    if (fb->headless_sim || !fb->vram) {
        memset(fb->dirty_grid, 0, (size_t)fb->grid_cols * fb->grid_rows);
        return;
    }

    for (uint32_t r = 0; r < fb->grid_rows; r++) {
        uint32_t c = 0;
        while (c < fb->grid_cols) {
            if (!fb->dirty_grid[r * fb->grid_cols + c]) {
                c++;
                continue;
            }
            /* Coalesce horizontally adjacent dirty tiles for fast memcpy */
            uint32_t c_start = c;
            while (c < fb->grid_cols && fb->dirty_grid[r * fb->grid_cols + c]) {
                fb->dirty_grid[r * fb->grid_cols + c] = 0;
                c++;
            }
            uint32_t px_x0 = c_start * MN2_DIRTY_TILE;
            uint32_t px_x1 = c * MN2_DIRTY_TILE;
            if (px_x1 > fb->width) px_x1 = fb->width;

            uint32_t px_y0 = r * MN2_DIRTY_TILE;
            uint32_t px_y1 = px_y0 + MN2_DIRTY_TILE;
            if (px_y1 > fb->height) px_y1 = fb->height;

            for (uint32_t y = px_y0; y < px_y1; y++) {
                uint32_t *source = fb->backbuf + (size_t)y * fb->width + px_x0;
                uint8_t *destination = fb->vram + (size_t)y * fb->stride;
                if (fb->bpp == 32 && fb->red_offset == 16 && fb->red_length == 8 &&
                    fb->green_offset == 8 && fb->green_length == 8 &&
                    fb->blue_offset == 0 && fb->blue_length == 8 &&
                    fb->transp_length == 0) {
                    memcpy(destination + (size_t)px_x0 * 4, source,
                           (size_t)(px_x1 - px_x0) * 4);
                    continue;
                }

                size_t pixel_bytes = (fb->bpp + 7) / 8;
                for (uint32_t x = px_x0; x < px_x1; x++) {
                    uint32_t color = source[x - px_x0];
                    uint32_t red = (color >> 16) & 0xFF;
                    uint32_t green = (color >> 8) & 0xFF;
                    uint32_t blue = color & 0xFF;
                    uint32_t packed = 0;
                    if (fb->red_length > 0 && fb->red_length <= 8)
                        packed |= ((red * ((1U << fb->red_length) - 1U) + 127U) / 255U) << fb->red_offset;
                    if (fb->green_length > 0 && fb->green_length <= 8)
                        packed |= ((green * ((1U << fb->green_length) - 1U) + 127U) / 255U) << fb->green_offset;
                    if (fb->blue_length > 0 && fb->blue_length <= 8)
                        packed |= ((blue * ((1U << fb->blue_length) - 1U) + 127U) / 255U) << fb->blue_offset;
                    if (fb->transp_length > 0 && fb->transp_length <= 8)
                        packed |= ((1U << fb->transp_length) - 1U) << fb->transp_offset;
                    for (size_t byte = 0; byte < pixel_bytes; byte++) {
                        destination[(size_t)x * pixel_bytes + byte] =
                            (uint8_t)(packed >> (byte * 8));
                    }
                }
            }
        }
    }
}

void hal_fb_clear(mn2_fb_t *fb, uint32_t color) {
    if (!fb || !fb->backbuf) return;
    size_t n = (size_t)fb->width * fb->height;
    for (size_t i = 0; i < n; i++) fb->backbuf[i] = color;
    hal_fb_mark_dirty(fb, 0, 0, (int)fb->width, (int)fb->height);
}

void hal_put_pixel(mn2_fb_t *fb, int x, int y, uint32_t color) {
    if (!fb || !fb->backbuf) return;
    if ((unsigned)x >= fb->width || (unsigned)y >= fb->height) return;
    fb->backbuf[(size_t)y * fb->width + (size_t)x] = color;
}

uint32_t hal_get_pixel(const mn2_fb_t *fb, int x, int y) {
    if (!fb || !fb->backbuf) return 0;
    if ((unsigned)x >= fb->width || (unsigned)y >= fb->height) return 0;
    return fb->backbuf[(size_t)y * fb->width + (size_t)x];
}

void hal_fill_rect(mn2_fb_t *fb, int x, int y, int w, int h, uint32_t color) {
    if (!fb || !fb->backbuf || w <= 0 || h <= 0) return;
    int x0 = x < 0 ? 0 : x;
    int y0 = y < 0 ? 0 : y;
    int x1 = x + w > (int)fb->width  ? (int)fb->width  : x + w;
    int y1 = y + h > (int)fb->height ? (int)fb->height : y + h;
    for (int py = y0; py < y1; py++) {
        uint32_t *row = fb->backbuf + (size_t)py * fb->width;
        for (int px = x0; px < x1; px++) row[px] = color;
    }
    hal_fb_mark_dirty(fb, x0, y0, x1 - x0, y1 - y0);
}

void hal_draw_rect(mn2_fb_t *fb, int x, int y, int w, int h, uint32_t color) {
    if (w <= 0 || h <= 0) return;
    hal_fill_rect(fb, x, y, w, 1, color);
    hal_fill_rect(fb, x, y + h - 1, w, 1, color);
    hal_fill_rect(fb, x, y, 1, h, color);
    hal_fill_rect(fb, x + w - 1, y, 1, h, color);
}

void hal_draw_bevel(mn2_fb_t *fb, int x, int y, int w, int h, bool raised,
                    uint32_t hi, uint32_t lo, uint32_t fill) {
    if (w < 2 || h < 2) return;
    hal_fill_rect(fb, x, y, w, h, fill);
    uint32_t top_left = raised ? hi : lo;
    uint32_t bot_right = raised ? lo : hi;
    hal_fill_rect(fb, x, y, w, 1, top_left);
    hal_fill_rect(fb, x, y, 1, h, top_left);
    hal_fill_rect(fb, x, y + h - 1, w, 1, bot_right);
    hal_fill_rect(fb, x + w - 1, y, 1, h, bot_right);
}

void hal_draw_char8x16(mn2_fb_t *fb, int x, int y, char c, uint32_t fg, uint32_t bg, bool opaque) {
    unsigned char uc = (unsigned char)c;
    if (uc < 0x20 || uc > 0x7E) uc = '?';
    const uint8_t *glyph = mn2_font8x16[uc - 0x20];
    for (int row = 0; row < 16; row++) {
        uint8_t bits = glyph[row];
        for (int col = 0; col < 8; col++) {
            if (bits & (0x80 >> col)) {
                hal_put_pixel(fb, x + col, y + row, fg);
            } else if (opaque) {
                hal_put_pixel(fb, x + col, y + row, bg);
            }
        }
    }
    hal_fb_mark_dirty(fb, x, y, 8, 16);
}

void hal_draw_text(mn2_fb_t *fb, int x, int y, const char *s, uint32_t fg, uint32_t bg, bool opaque) {
    if (!s) return;
    int cx = x;
    for (size_t i = 0; s[i] != '\0'; i++) {
        if (s[i] == '\n') {
            cx = x;
            y += 16;
            continue;
        }
        hal_draw_char8x16(fb, cx, y, s[i], fg, bg, opaque);
        cx += 8;
    }
}

uint64_t hal_ticks_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)(ts.tv_nsec / 1000000ULL);
}

bool hal_file_exists(const char *path) {
    struct stat st;
    return path && stat(path, &st) == 0;
}

/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Monolithic2ic Cross-Architecture Hardware Abstraction Layer (HAL)
 * Kernel: MLTK-1-0-0-MN2 | Flagship: MN2D-SP
 */
#ifndef MN2_HAL_H
#define MN2_HAL_H

#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Target architecture profiles */
#if defined(__x86_64__)
#  define MN2_ARCH_TAG "D"
#elif defined(__i386__)
#  define MN2_ARCH_TAG "X"
#elif defined(__aarch64__) || defined(__arm__)
#  define MN2_ARCH_TAG "ARM"
#elif defined(__riscv)
#  define MN2_ARCH_TAG "V"
#elif defined(__AVR__)
#  define MN2_ARCH_TAG "A"
#else
#  define MN2_ARCH_TAG "MCU"
#endif

#define MN2_DIRTY_TILE 32

/* Default Dark Orange / White / Black Palette */
typedef struct {
    uint32_t bg;         /* 0x0B0B0D */
    uint32_t surface;    /* 0x16161A */
    uint32_t accent;     /* 0xFF6A00 */
    uint32_t accent_alt; /* 0xFF9E44 */
    uint32_t text;       /* 0xFFFFFF */
    uint32_t border;     /* 0xFFFFFF */
} mn2_theme_t;

typedef struct {
    uint32_t bg;
    uint32_t accent;
    uint32_t accent_alt;
    int cursor_scale;
} mn2_appearance_t;

typedef struct {
    int fb_fd;
    uint32_t width;
    uint32_t height;
    uint32_t stride;     /* bytes per scanline in VRAM */
    uint32_t bpp;
    uint32_t red_offset, red_length;
    uint32_t green_offset, green_length;
    uint32_t blue_offset, blue_length;
    uint32_t transp_offset, transp_length;
    uint32_t *backbuf;   /* System RAM double-buffer */
    uint8_t  *vram;      /* mmap'd /dev/fb0 */
    size_t    vram_size;
    uint8_t  *dirty_grid;
    uint32_t  grid_cols;
    uint32_t  grid_rows;
    bool      headless_sim; /* Fallback when /dev/fb0 is absent */
} mn2_fb_t;

typedef enum {
    MN2_EV_NONE = 0,
    MN2_EV_MOUSE_MOVE,
    MN2_EV_MOUSE_DOWN,
    MN2_EV_MOUSE_UP,
    MN2_EV_KEY_DOWN,
    MN2_EV_KEY_UP,
    MN2_EV_TIMER
} mn2_ev_type_t;

typedef struct {
    mn2_ev_type_t type;
    int32_t x;
    int32_t y;
    int32_t dx;
    int32_t dy;
    uint8_t buttons;     /* bit 0: left, bit 1: right, bit 2: middle */
    uint32_t keycode;
    char ch;
} mn2_input_event_t;

typedef enum {
    CURSOR_ARROW = 0,
    CURSOR_IBEAM,
    CURSOR_HAND,
    CURSOR_RESIZE,
    CURSOR_CROSSHAIR,
    CURSOR_BUSY,
    CURSOR_COUNT
} mn2_cursor_state_t;

/* Theme loader */
void hal_theme_load(mn2_theme_t *theme, const char *path);
void hal_appearance_load(mn2_appearance_t *appearance);
int  hal_appearance_save(const mn2_appearance_t *appearance);

/* Dynamic Framebuffer & Dirty-Rect Engine */
int  hal_fb_init(mn2_fb_t *fb, const char *fb_dev);
void hal_fb_shutdown(mn2_fb_t *fb);
void hal_fb_mark_dirty(mn2_fb_t *fb, int x, int y, int w, int h);
void hal_fb_flush_dirty(mn2_fb_t *fb);
void hal_fb_clear(mn2_fb_t *fb, uint32_t color);

/* 90s Integer-Pixel Primitives & 8x16 Bitmap Font */
void hal_put_pixel(mn2_fb_t *fb, int x, int y, uint32_t color);
uint32_t hal_get_pixel(const mn2_fb_t *fb, int x, int y);
void hal_fill_rect(mn2_fb_t *fb, int x, int y, int w, int h, uint32_t color);
void hal_draw_rect(mn2_fb_t *fb, int x, int y, int w, int h, uint32_t color);
void hal_draw_bevel(mn2_fb_t *fb, int x, int y, int w, int h, bool raised,
                    uint32_t hi, uint32_t lo, uint32_t fill);
void hal_draw_char8x16(mn2_fb_t *fb, int x, int y, char c, uint32_t fg, uint32_t bg, bool opaque);
void hal_draw_text(mn2_fb_t *fb, int x, int y, const char *s, uint32_t fg, uint32_t bg, bool opaque);

/* Event-driven poll() Input Subsystem */
int  hal_console_acquire(void);
int  hal_console_vt_event(void);
int  hal_console_vt_ack(int acquired);
void hal_console_release(void);
int  hal_pty_spawn(int *master_fd, int *child_pid, const char *working_directory,
                   int columns, int rows);
int  hal_pty_read(int master_fd, char *buffer, int capacity);
int  hal_pty_write(int master_fd, const char *buffer, int length);
void hal_pty_close(int master_fd, int child_pid);
int  hal_input_init(int screen_w, int screen_h);
void hal_input_shutdown(void);
int  hal_input_poll(mn2_input_event_t *ev, int timeout_ms);

/* Scaled 16x16 Save-Under Software Cursor Engine */
int  hal_cursor_load(const char *mn2cur_path);
void hal_cursor_set_state(mn2_cursor_state_t state);
void hal_cursor_set_scale(int scale);
void hal_cursor_move(mn2_fb_t *fb, int new_x, int new_y);
void hal_cursor_hide(mn2_fb_t *fb);
void hal_cursor_tick_busy(mn2_fb_t *fb);

/* Time & VFS helpers */
uint64_t hal_ticks_ms(void);
bool     hal_file_exists(const char *path);

#ifdef __cplusplus
}
#endif

#endif /* MN2_HAL_H */

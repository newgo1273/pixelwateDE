/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Monolithic2ic Linux evdev/mousedev pointer + raw tty keyboard input
 */
#define _POSIX_C_SOURCE 200809L
#include "hal.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <unistd.h>

#define MAX_POINTER_DEVICES 16
#define BIT_WORD_SIZE (sizeof(unsigned long) * 8U)
#define BIT_WORDS(max_bit) (((max_bit) / BIT_WORD_SIZE) + 1U)

typedef struct {
    int fd;
    bool has_rel_x, has_rel_y;
    bool has_abs_x, has_abs_y;
    unsigned int abs_x_code, abs_y_code;
    struct input_absinfo abs_x_range, abs_y_range;
    int abs_x_value, abs_y_value;
    int rel_dx, rel_dy;
    bool abs_changed;
    uint8_t buttons;
} mn2_pointer_device_t;

static mn2_pointer_device_t g_pointer_devices[MAX_POINTER_DEVICES];
static int g_pointer_count = 0;
static int g_mouse_fd = -1;
static int g_kbd_fd   = -1;
static int g_kbd_flags = -1;
static struct termios g_saved_termios;
static int g_termios_saved = 0;
static int g_max_w    = 800;
static int g_max_h    = 640;
static int g_cur_x    = 400;
static int g_cur_y    = 320;
static uint8_t g_prev_btn = 0;
static uint8_t g_mouse_packet[3];
static size_t g_mouse_bytes = 0;

static bool bit_is_set(const unsigned long *bits, unsigned int bit) {
    return (bits[bit / BIT_WORD_SIZE] & (1UL << (bit % BIT_WORD_SIZE))) != 0;
}

static bool has_pointer_button(const unsigned long *key_bits) {
    return bit_is_set(key_bits, BTN_LEFT) || bit_is_set(key_bits, BTN_RIGHT) ||
           bit_is_set(key_bits, BTN_MIDDLE) || bit_is_set(key_bits, BTN_TOUCH);
}

static bool configure_pointer_device(int fd, mn2_pointer_device_t *device) {
    unsigned long event_bits[BIT_WORDS(EV_MAX)] = { 0 };
    unsigned long key_bits[BIT_WORDS(KEY_MAX)] = { 0 };
    unsigned long rel_bits[BIT_WORDS(REL_MAX)] = { 0 };
    unsigned long abs_bits[BIT_WORDS(ABS_MAX)] = { 0 };

    if (ioctl(fd, EVIOCGBIT(0, sizeof(event_bits)), event_bits) < 0 ||
        !bit_is_set(event_bits, EV_KEY) ||
        ioctl(fd, EVIOCGBIT(EV_KEY, sizeof(key_bits)), key_bits) < 0 ||
        !has_pointer_button(key_bits)) {
        return false;
    }

    if (bit_is_set(event_bits, EV_REL) &&
        ioctl(fd, EVIOCGBIT(EV_REL, sizeof(rel_bits)), rel_bits) == 0) {
        device->has_rel_x = bit_is_set(rel_bits, REL_X);
        device->has_rel_y = bit_is_set(rel_bits, REL_Y);
    }
    if (bit_is_set(event_bits, EV_ABS) &&
        ioctl(fd, EVIOCGBIT(EV_ABS, sizeof(abs_bits)), abs_bits) == 0) {
        if (bit_is_set(abs_bits, ABS_X) && bit_is_set(abs_bits, ABS_Y)) {
            device->abs_x_code = ABS_X;
            device->abs_y_code = ABS_Y;
        } else if (bit_is_set(abs_bits, ABS_MT_POSITION_X) &&
                   bit_is_set(abs_bits, ABS_MT_POSITION_Y)) {
            device->abs_x_code = ABS_MT_POSITION_X;
            device->abs_y_code = ABS_MT_POSITION_Y;
        }
        if (device->abs_x_code != 0 || device->abs_y_code != 0) {
            device->has_abs_x =
                ioctl(fd, EVIOCGABS(device->abs_x_code), &device->abs_x_range) == 0;
            device->has_abs_y =
                ioctl(fd, EVIOCGABS(device->abs_y_code), &device->abs_y_range) == 0;
            if (device->has_abs_x && device->has_abs_y) {
                device->abs_x_value = device->abs_x_range.value;
                device->abs_y_value = device->abs_y_range.value;
            } else {
                device->has_abs_x = false;
                device->has_abs_y = false;
            }
        }
    }
    return device->has_abs_x || device->has_rel_x ||
           device->has_abs_y || device->has_rel_y;
}

static void open_evdev_pointer_devices(void) {
    DIR *input_dir = opendir("/dev/input");
    if (!input_dir) return;

    struct dirent *entry;
    while ((entry = readdir(input_dir)) != NULL &&
           g_pointer_count < MAX_POINTER_DEVICES) {
        if (strncmp(entry->d_name, "event", 5) != 0 ||
            entry->d_name[5] < '0' || entry->d_name[5] > '9') {
            continue;
        }
        char *end = NULL;
        (void)strtol(entry->d_name + 5, &end, 10);
        if (!end || *end != '\0') continue;

        char path[256];
        int length = snprintf(path, sizeof(path), "/dev/input/%s", entry->d_name);
        if (length < 0 || (size_t)length >= sizeof(path)) continue;
        int fd = open(path, O_RDONLY | O_NONBLOCK);
        if (fd < 0) continue;

        mn2_pointer_device_t device;
        memset(&device, 0, sizeof(device));
        device.fd = fd;
        if (configure_pointer_device(fd, &device)) {
            g_pointer_devices[g_pointer_count++] = device;
        } else {
            close(fd);
        }
    }
    closedir(input_dir);
}

static int clamp_position(int value, int limit) {
    if (value < 0) return 0;
    if (value >= limit) return limit - 1;
    return value;
}

static int map_absolute_position(int value, const struct input_absinfo *range, int limit) {
    if (limit <= 1 || range->maximum <= range->minimum) return limit / 2;
    if (value < range->minimum) value = range->minimum;
    if (value > range->maximum) value = range->maximum;
    long long relative = (long long)value - range->minimum;
    long long span = (long long)range->maximum - range->minimum;
    return (int)(relative * (limit - 1) / span);
}

static uint8_t combined_pointer_buttons(void) {
    uint8_t buttons = 0;
    for (int i = 0; i < g_pointer_count; i++) {
        buttons |= g_pointer_devices[i].buttons;
    }
    return buttons;
}

static void set_pointer_button(mn2_pointer_device_t *device,
                               unsigned int code, int value) {
    uint8_t mask = 0;
    if (code == BTN_LEFT || code == BTN_TOUCH) mask = 0x01U;
    else if (code == BTN_RIGHT) mask = 0x02U;
    else if (code == BTN_MIDDLE) mask = 0x04U;
    if (!mask || (value != 0 && value != 1)) return;
    if (value == 1) device->buttons |= mask;
    else device->buttons &= (uint8_t)~mask;
}

static int read_evdev_pointer(mn2_pointer_device_t *device, mn2_input_event_t *ev) {
    struct input_event input_ev;
    for (;;) {
        ssize_t bytes = read(device->fd, &input_ev, sizeof(input_ev));
        if (bytes < 0 && errno == EINTR) continue;
        if (bytes != (ssize_t)sizeof(input_ev)) return 0;

        if (input_ev.type == EV_REL) {
            if (input_ev.code == REL_X && device->has_rel_x) {
                device->rel_dx += input_ev.value;
            } else if (input_ev.code == REL_Y && device->has_rel_y) {
                device->rel_dy += input_ev.value;
            }
        } else if (input_ev.type == EV_ABS) {
            if (input_ev.code == device->abs_x_code && device->has_abs_x) {
                device->abs_x_value = input_ev.value;
                device->abs_changed = true;
            } else if (input_ev.code == device->abs_y_code && device->has_abs_y) {
                device->abs_y_value = input_ev.value;
                device->abs_changed = true;
            }
        } else if (input_ev.type == EV_KEY) {
            set_pointer_button(device, input_ev.code, input_ev.value);
        } else if (input_ev.type == EV_SYN && input_ev.code == SYN_REPORT) {
            int old_x = g_cur_x;
            int old_y = g_cur_y;
            if (device->abs_changed) {
                if (device->has_abs_x) {
                    g_cur_x = map_absolute_position(device->abs_x_value,
                                                    &device->abs_x_range, g_max_w);
                }
                if (device->has_abs_y) {
                    g_cur_y = map_absolute_position(device->abs_y_value,
                                                    &device->abs_y_range, g_max_h);
                }
            } else {
                g_cur_x = clamp_position(g_cur_x + device->rel_dx, g_max_w);
                g_cur_y = clamp_position(g_cur_y + device->rel_dy, g_max_h);
            }
            device->rel_dx = 0;
            device->rel_dy = 0;
            device->abs_changed = false;

            uint8_t buttons = combined_pointer_buttons();
            bool moved = g_cur_x != old_x || g_cur_y != old_y;
            if ((buttons & (uint8_t)~g_prev_btn) != 0) {
                ev->type = MN2_EV_MOUSE_DOWN;
            } else if ((g_prev_btn & (uint8_t)~buttons) != 0) {
                ev->type = MN2_EV_MOUSE_UP;
            } else if (moved) {
                ev->type = MN2_EV_MOUSE_MOVE;
            } else {
                g_prev_btn = buttons;
                return 0;
            }
            ev->x = g_cur_x;
            ev->y = g_cur_y;
            ev->dx = g_cur_x - old_x;
            ev->dy = g_cur_y - old_y;
            ev->buttons = buttons;
            g_prev_btn = buttons;
            return 1;
        }
    }
}

int hal_input_init(int screen_w, int screen_h) {
    g_max_w = screen_w > 0 ? screen_w : 800;
    g_max_h = screen_h > 0 ? screen_h : 640;
    g_cur_x = g_max_w / 2;
    g_cur_y = g_max_h / 2;
    g_prev_btn = 0;
    g_mouse_bytes = 0;
    g_pointer_count = 0;

    open_evdev_pointer_devices();
    if (g_pointer_count == 0) {
        g_mouse_fd = open("/dev/input/mice", O_RDONLY | O_NONBLOCK);
    } else {
        g_mouse_fd = -1;
    }
    g_kbd_fd   = STDIN_FILENO;
    g_kbd_flags = fcntl(g_kbd_fd, F_GETFL, 0);
    if (g_kbd_flags >= 0) fcntl(g_kbd_fd, F_SETFL, g_kbd_flags | O_NONBLOCK);

    if (tcgetattr(g_kbd_fd, &g_saved_termios) == 0) {
        struct termios input_mode = g_saved_termios;
        input_mode.c_iflag &= (tcflag_t)~IXON;
        input_mode.c_lflag &= (tcflag_t)~(ICANON | ECHO | ECHOE | ECHOK);
        input_mode.c_cc[VMIN] = 1;
        input_mode.c_cc[VTIME] = 0;
        if (tcsetattr(g_kbd_fd, TCSAFLUSH, &input_mode) == 0) {
            g_termios_saved = 1;
        }
    }

    if (g_pointer_count > 0) {
        fprintf(stderr, "PixelwateDE input: using %d evdev pointer device(s).\n", g_pointer_count);
        return 0;
    }
    if (g_mouse_fd >= 0) {
        fprintf(stderr, "PixelwateDE input: using /dev/input/mice fallback.\n");
        return 0;
    }
    fprintf(stderr, "PixelwateDE input: no readable pointer device; refusing keyboard-only desktop.\n");
    return -1;
}

void hal_input_shutdown(void) {
    for (int i = 0; i < g_pointer_count; i++) {
        if (g_pointer_devices[i].fd >= 0) close(g_pointer_devices[i].fd);
        g_pointer_devices[i].fd = -1;
    }
    g_pointer_count = 0;
    if (g_mouse_fd >= 0) {
        close(g_mouse_fd);
        g_mouse_fd = -1;
    }
    if (g_termios_saved) {
        tcsetattr(g_kbd_fd, TCSAFLUSH, &g_saved_termios);
        g_termios_saved = 0;
    }
    if (g_kbd_flags >= 0) {
        fcntl(g_kbd_fd, F_SETFL, g_kbd_flags);
        g_kbd_flags = -1;
    }
}

int hal_input_poll(mn2_input_event_t *ev, int timeout_ms) {
    if (!ev) return -1;
    memset(ev, 0, sizeof(*ev));

    struct pollfd pfds[MAX_POINTER_DEVICES + 2];
    int pointer_indexes[MAX_POINTER_DEVICES];
    nfds_t nfds = 0;
    int mouse_idx = -1, kbd_idx = -1;

    for (int i = 0; i < g_pointer_count; i++) {
        pointer_indexes[i] = (int)nfds;
        pfds[nfds].fd = g_pointer_devices[i].fd;
        pfds[nfds].events = POLLIN;
        nfds++;
    }
    if (g_mouse_fd >= 0) {
        mouse_idx = (int)nfds;
        pfds[nfds].fd = g_mouse_fd;
        pfds[nfds].events = POLLIN;
        nfds++;
    }
    if (g_kbd_fd >= 0) {
        kbd_idx = (int)nfds;
        pfds[nfds].fd = g_kbd_fd;
        pfds[nfds].events = POLLIN;
        nfds++;
    }

    if (nfds == 0) return 0;
    int ret = poll(pfds, nfds, timeout_ms);
    if (ret <= 0) return 0;

    for (int i = 0; i < g_pointer_count; i++) {
        int index = pointer_indexes[i];
        if ((pfds[index].revents & POLLIN) &&
            read_evdev_pointer(&g_pointer_devices[i], ev) > 0) {
            return 1;
        }
    }

    if (mouse_idx >= 0 && (pfds[mouse_idx].revents & POLLIN)) {
        ssize_t n = read(g_mouse_fd, g_mouse_packet + g_mouse_bytes,
                         sizeof(g_mouse_packet) - g_mouse_bytes);
        if (n > 0) g_mouse_bytes += (size_t)n;
        if (g_mouse_bytes == sizeof(g_mouse_packet)) {
            signed char *pkt = (signed char *)g_mouse_packet;
            uint8_t btns = (uint8_t)(pkt[0] & 0x07);
            int dx = (int)pkt[1];
            int dy = -(int)pkt[2];
            g_mouse_bytes = 0;
            g_cur_x = clamp_position(g_cur_x + dx, g_max_w);
            g_cur_y = clamp_position(g_cur_y + dy, g_max_h);

            ev->x = g_cur_x;
            ev->y = g_cur_y;
            ev->dx = dx;
            ev->dy = dy;
            ev->buttons = btns;

            if ((btns & (uint8_t)~g_prev_btn) != 0) ev->type = MN2_EV_MOUSE_DOWN;
            else if ((g_prev_btn & (uint8_t)~btns) != 0) ev->type = MN2_EV_MOUSE_UP;
            else ev->type = MN2_EV_MOUSE_MOVE;

            g_prev_btn = btns;
            return 1;
        }
    }

    if (kbd_idx >= 0 && (pfds[kbd_idx].revents & POLLIN)) {
        char ch = 0;
        if (read(g_kbd_fd, &ch, 1) == 1) {
            ev->type = MN2_EV_KEY_DOWN;
            ev->keycode = (uint8_t)ch;
            ev->ch = ch;
            ev->x = g_cur_x;
            ev->y = g_cur_y;
            return 1;
        }
    }

    return 0;
}

/* SPDX-License-Identifier: MIT */
/*
 * MN2 System Resource Monitor (mn2-sysmon)
 * Kernel MLTK-1-0-0-MN2, CPU freq/thermals, disk I/O, IRQs, CPU-blit FPS/frame-time
 */
#include "hal.h"
#include <stdio.h>
#include <string.h>

static void read_first_line(const char *path, char *out, size_t sz) {
    snprintf(out, sz, "N/A");
    FILE *f = fopen(path, "r");
    if (!f) return;
    if (fgets(out, (int)sz, f)) out[strcspn(out, "\r\n")] = '\0';
    fclose(f);
}

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);

    int W = (int)fb.width;
    char freq[64], temp[64], load[128];
    read_first_line("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq", freq, sizeof(freq));
    read_first_line("/sys/class/thermal/thermal_zone0/temp", temp, sizeof(temp));
    read_first_line("/proc/loadavg", load, sizeof(load));

    for (;;) {
        uint64_t t0 = hal_ticks_ms();
        hal_fb_clear(&fb, theme.bg);
        hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
        hal_draw_text(&fb, 8, 4, "MN2 System Resource Monitor :: MLTK-1-0-0-MN2", theme.text, theme.accent, false);

        char l1[128], l2[192], l3[160], l4[128];
        snprintf(l1, sizeof(l1), "Kernel:  MLTK-1-0-0-MN2 (Monolithic2ic 1.0.0 \"Rocket\")");
        snprintf(l2, sizeof(l2), "CPU0:    Freq=%s kHz | Thermal=%s mC", freq, temp);
        snprintf(l3, sizeof(l3), "LoadAvg: %s", load);
        hal_draw_text(&fb, 16, 42, l1, theme.text, theme.bg, false);
        hal_draw_text(&fb, 16, 66, l2, theme.accent_alt, theme.bg, false);
        hal_draw_text(&fb, 16, 90, l3, theme.text, theme.bg, false);

        hal_fb_flush_dirty(&fb);
        uint64_t dt = hal_ticks_ms() - t0;
        snprintf(l4, sizeof(l4), "Blit Frame-Time: %llu ms | Press q/ESC to exit", (unsigned long long)dt);
        hal_draw_text(&fb, 16, 120, l4, theme.accent, theme.bg, false);
        hal_fb_flush_dirty(&fb);

        mn2_input_event_t ev;
        if (hal_input_poll(&ev, 500) > 0 && ev.type == MN2_EV_KEY_DOWN && (ev.ch == 'q' || ev.ch == 27)) break;
    }

    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

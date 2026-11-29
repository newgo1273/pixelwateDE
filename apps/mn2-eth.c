/* SPDX-License-Identifier: MIT */
/*
 * MN2 Ethernet Manager (mn2-eth) — eth0/enp* status, RX/TX graph, DHCP/static IP
 */
#include "hal.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    mn2_theme_t theme;
    hal_theme_load(&theme, "/mn2/config/theme.conf");
    mn2_fb_t fb;
    if (hal_fb_init(&fb, "/dev/fb0") != 0) return 1;
    hal_input_init((int)fb.width, (int)fb.height);

    int W = (int)fb.width;
    char rx_bytes[64] = "0", tx_bytes[64] = "0", mac[64] = "00:00:00:00:00:00";
    FILE *f;
    if ((f = fopen("/sys/class/net/eth0/address", "r"))) {
        if (fgets(mac, sizeof(mac), f)) mac[strcspn(mac, "\r\n")] = '\0';
        fclose(f);
    }
    if ((f = fopen("/sys/class/net/eth0/statistics/rx_bytes", "r"))) {
        if (fgets(rx_bytes, sizeof(rx_bytes), f)) rx_bytes[strcspn(rx_bytes, "\r\n")] = '\0';
        fclose(f);
    }
    if ((f = fopen("/sys/class/net/eth0/statistics/tx_bytes", "r"))) {
        if (fgets(tx_bytes, sizeof(tx_bytes), f)) tx_bytes[strcspn(tx_bytes, "\r\n")] = '\0';
        fclose(f);
    }

    hal_fb_clear(&fb, theme.bg);
    hal_fill_rect(&fb, 0, 0, W, 24, theme.accent);
    hal_draw_text(&fb, 8, 4, "MN2 Ethernet Manager (/etc/network/interfaces)", theme.text, theme.accent, false);

    char info[160];
    snprintf(info, sizeof(info), "Interface: eth0 | MAC: %s", mac);
    hal_draw_text(&fb, 16, 44, info, theme.text, theme.bg, false);
    snprintf(info, sizeof(info), "RX Bytes: %s | TX Bytes: %s", rx_bytes, tx_bytes);
    hal_draw_text(&fb, 16, 68, info, theme.accent_alt, theme.bg, false);
    hal_draw_text(&fb, 16, 100, "[R] Renew DHCP (dhclient eth0) | [Q] Quit", theme.text, theme.bg, false);
    hal_fb_flush_dirty(&fb);

    mn2_input_event_t ev;
    while (hal_input_poll(&ev, 200) >= 0) {
        if (ev.type == MN2_EV_KEY_DOWN) {
            if (ev.ch == 'q' || ev.ch == 27) break;
            if (ev.ch == 'r') system("dhclient eth0 >/dev/null 2>&1 &");
        }
    }
    hal_input_shutdown();
    hal_fb_shutdown(&fb);
    return 0;
}

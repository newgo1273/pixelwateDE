#!/bin/bash
# Monolithic2ic Dynamic Resolution Switcher
RES="${1:-}"
if [ "$RES" = "--list" ]; then
    if [ -r /sys/class/graphics/fb0/modes ]; then
        cat /sys/class/graphics/fb0/modes
    else
        echo "800x640"
        echo "1024x768"
        echo "1280x720"
        echo "1920x1080"
    fi
    exit 0
fi

if ! echo "$RES" | grep -Eq '^[0-9]+x[0-9]+$'; then
    echo "Usage: mn2-res <W>x<H> | --list"
    exit 1
fi

W="${RES%x*}"
H="${RES#*x}"
if command -v fbset >/dev/null 2>&1 && [ -e /dev/fb0 ]; then
    fbset -xres "$W" -yres "$H" -depth 32 2>/dev/null || true
fi

mkdir -p "${HOME}/.config/mn2"
printf "DISPLAY_MODE=%s\nDISPLAY_BPP=32\n" "$RES" > "${HOME}/.config/mn2/display.conf"
if [ "$(id -u)" -eq 0 ]; then
    sed -i "s/^DISPLAY_MODE=.*/DISPLAY_MODE=${RES}/" /mn2/config/display.conf 2>/dev/null || true
fi
echo "Resolution set to ${RES}."

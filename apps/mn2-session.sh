#!/bin/bash
# Monolithic2ic Session Manager — Loads per-user ~/.config/mn2/ overrides and launches the WMDE
USER_NAME="${1:-mn2}"
WMDE_REQ="${2:-}"

USER_HOME="$(eval echo "~${USER_NAME}")"
[ -d "$USER_HOME" ] || USER_HOME="/home/${USER_NAME}"

# Load global defaults
[ -f /mn2/config/wmde.conf ] && . /mn2/config/wmde.conf
[ -f /mn2/config/display.conf ] && . /mn2/config/display.conf
[ -f /mn2/config/theme.conf ] && . /mn2/config/theme.conf

# Per-user overrides (~/.config/mn2/)
USER_CFG="${USER_HOME}/.config/mn2"
[ -f "${USER_CFG}/wmde.conf" ] && . "${USER_CFG}/wmde.conf"
[ -f "${USER_CFG}/display.conf" ] && . "${USER_CFG}/display.conf"
[ -f "${USER_CFG}/theme.conf" ] && . "${USER_CFG}/theme.conf"

TARGET_WMDE="${WMDE_REQ:-${WMDE:-P}}"
export MN2_USER="$USER_NAME"
export HOME="$USER_HOME"
export DISPLAY_MODE="${DISPLAY_MODE:-800x640}"

case "$TARGET_WMDE" in
    P|Pixewate|PixelwateDE)
        exec /mn2/wmde/pixewate
        ;;
    K|KDE)
        exec startx /usr/bin/startplasma-x11 -- -config /etc/X11/xorg.conf
        ;;
    XC|XFCE)
        exec startx /usr/bin/startxfce4 -- -config /etc/X11/xorg.conf
        ;;
    QE)
        exec startx /usr/bin/qe-session -- -config /etc/X11/xorg.conf
        ;;
    G|GNOME)
        exec startx /usr/bin/gnome-session -- -config /etc/X11/xorg.conf
        ;;
    LXQ|LXQt)
        exec startx /usr/bin/startlxqt -- -config /etc/X11/xorg.conf
        ;;
    LXD|LXDE)
        exec startx /usr/bin/startlxde -- -config /etc/X11/xorg.conf
        ;;
    TTY)
        exec /bin/bash -l
        ;;
    *)
        exec /mn2/wmde/pixewate
        ;;
esac

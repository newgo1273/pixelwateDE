#!/bin/bash
# Monolithic2ic WMDE Switcher
NEW_WMDE="${1:-}"
if [ -z "$NEW_WMDE" ]; then
    echo "Usage: mn2-switch-de <P|K|XC|QE|G|LXQ|LXD|TTY>"
    exit 1
fi
CFG_DIR="${HOME}/.config/mn2"
mkdir -p "$CFG_DIR"
printf "WMDE=%s\n" "$NEW_WMDE" > "${CFG_DIR}/wmde.conf"
if [ "$(id -u)" -eq 0 ]; then
    sed -i "s/^WMDE=.*/WMDE=${NEW_WMDE}/" /mn2/config/wmde.conf 2>/dev/null || true
fi
echo "Default WMDE switched to [${NEW_WMDE}]. Re-login or restart session to apply."

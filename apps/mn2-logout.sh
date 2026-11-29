#!/bin/bash
# Monolithic2ic Session Logout / Power Helper
ACTION="${1:-logout}"
case "$ACTION" in
    logout)
        pkill -x pixewate 2>/dev/null || true
        ;;
    reboot)
        sync
        reboot -f 2>/dev/null || systemctl reboot
        ;;
    poweroff)
        sync
        poweroff -f 2>/dev/null || systemctl poweroff
        ;;
    *)
        echo "Usage: mn2-logout [logout|reboot|poweroff]"
        exit 1
        ;;
esac

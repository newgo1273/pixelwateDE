#!/bin/bash
# Monolithic2ic 1.0.0 "Rocket" — First-Boot Utilitarian TUI OOBE Wizard
set -u

clear
printf '\e[38;2;255;106;0m================================================================\e[0m\n'
printf '\e[38;2;255;255;255m  Monolithic2ic 1.0.0 "Rocket" [MN2D-SP] — First-Boot Setup\e[0m\n'
printf '\e[38;2;255;158;68m  "Pixelated Operating system" | Kernel: MLTK-1-0-0-MN2\e[0m\n'
printf '\e[38;2;255;106;0m================================================================\e[0m\n\n'

read -rp "1. Enter primary username [mn2]: " NEW_USER
NEW_USER="${NEW_USER:-mn2}"

if ! id "$NEW_USER" >/dev/null 2>&1; then
    useradd -m -s /bin/bash -G sudo,video,input "$NEW_USER" 2>/dev/null || true
fi

printf "2. Set password for %s (leave blank to keep default):\n" "$NEW_USER"
read -rsp "   Password: " PASS1; echo
if [ -n "$PASS1" ]; then
    echo "${NEW_USER}:${PASS1}" | chpasswd 2>/dev/null || true
fi

printf "\n3. Probing supported framebuffer modes:\n"
if [ -r /sys/class/graphics/fb0/modes ]; then
    cat /sys/class/graphics/fb0/modes | sed 's/^/   - /'
else
    printf "   - 800x640 (Default VirtualBox)\n   - 1024x768\n   - 1280x720\n"
fi
read -rp "   Select resolution [800x640]: " RES
RES="${RES:-800x640}"
sed -i "s/^DISPLAY_MODE=.*/DISPLAY_MODE=${RES}/" /mn2/config/display.conf 2>/dev/null || true

printf "\n4. Select Default WMDE:\n"
printf "   [P]   PixelwateDE (Default framebuffer pixel desktop)\n"
printf "   [K]   KDE\n"
printf "   [XC]  XFCE\n"
printf "   [QE]  QE\n"
printf "   [G]   GNOME\n"
printf "   [LXQ] LXQt\n"
printf "   [LXD] LXDE\n"
read -rp "   Choice [P]: " WMDE_CHOICE
WMDE_CHOICE="${WMDE_CHOICE:-P}"
sed -i "s/^WMDE=.*/WMDE=${WMDE_CHOICE}/" /mn2/config/wmde.conf 2>/dev/null || true

touch /mn2/config/oobe.done
printf '\n\e[38;2;255;106;0mSetup complete! Launching Monolithic2ic login...\e[0m\n'
sleep 1

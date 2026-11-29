#!/bin/bash
# Exploration — Official Lynx-based Lightweight TUI Web Browser (~4 MB RAM)
# Architecture-gated: excluded on [A] Arduino and [MCU] builds.
BUILD_ID="$(cat /mn2/config/build-id 2>/dev/null || echo MN2D-Debian-PixelwateDE)"
case "$BUILD_ID" in
    MN2A-*|MN2MCU-*)
        echo "Exploration is not available on embedded [A]/[MCU] builds." >&2
        exit 1
        ;;
esac
export LYNX_LSS="/mn2/config/exploration.lss"
exec lynx -lss="$LYNX_LSS" "${@:-file:///mn2/config/releases.list}"

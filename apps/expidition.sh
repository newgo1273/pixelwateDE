#!/bin/bash
# Expidition — Official Chromium-based Graphical Web Browser (100% CPU + 1024 MB RAM capped)
# Architecture-gated: excluded on [A] Arduino and [MCU] builds.
BUILD_ID="$(cat /mn2/config/build-id 2>/dev/null || echo MN2D-Debian-PixelwateDE)"
case "$BUILD_ID" in
    MN2A-*|MN2MCU-*)
        echo "Expidition is not available on embedded [A]/[MCU] builds." >&2
        exit 1
        ;;
esac
BIN="$(command -v chromium || command -v chromium-browser || true)"
if [ -z "$BIN" ]; then
    echo "Chromium binary not installed. Falling back to Exploration TUI..."
    exec /mn2/apps/exploration "$@"
fi
exec "$BIN" \
    --disable-gpu \
    --disable-gpu-compositing \
    --renderer-process-limit=2 \
    --js-flags="--max-old-space-size=256" \
    --no-sandbox \
    "$@"

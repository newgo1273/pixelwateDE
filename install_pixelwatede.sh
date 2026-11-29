#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
DEFAULT_OUTPUT="${PROJECT_DIR}/MN2D-Debian-Live.iso"
ORANGE=$'\033[38;2;255;106;0m'
GRAY=$'\033[38;2;145;145;145m'
RESET=$'\033[0m'

for required_path in \
    "${PROJECT_DIR}/build_debian_live.sh" \
    "${PROJECT_DIR}/debian-live/config" \
    "${PROJECT_DIR}/rootfs/mn2/config" \
    "${PROJECT_DIR}/wmde/pixewate/pixewate.rs"; do
    if [[ ! -e "$required_path" ]]; then
        echo "Run this installer from the complete PixelwateDE source tree; missing: ${required_path}" >&2
        exit 1
    fi
done

if [[ ! -t 0 ]]; then
    echo "Run the PixelwateDE installer from an interactive terminal." >&2
    exit 1
fi
if [[ ! -r /etc/os-release ]] || ! command -v apt-get >/dev/null 2>&1 ||
   ! command -v dpkg >/dev/null 2>&1; then
    echo "This installer needs a Debian/Ubuntu build host with apt." >&2
    exit 1
fi

. /etc/os-release
case "${ID:-}" in
    debian|ubuntu) ;;
    *)
        echo "Supported build hosts are Debian and Ubuntu; detected ${PRETTY_NAME:-unknown}." >&2
        exit 1
        ;;
esac
if [[ "$(dpkg --print-architecture)" != amd64 ]]; then
    echo "The current PixelwateDE live image is built for amd64 hosts." >&2
    exit 1
fi

printf '%s' "$ORANGE"
cat <<'ASCII'
 /$$$$$$$  /$$                         /$$                         /$$
| $$__  $$|__/                        | $$                        | $$
| $$  \ $$ /$$ /$$    /$$ /$$$$$$$  /$$$$$$$ /$$ /$$ /$$ /$$$$$$ | $$$$$$$
| $$$$$$$/| $$|  $$  /$$/| $$__  $$| $$__  $$| $$| $$| $$|____  $$| $$__  $$
| $$____/ | $$ \  $$/$$/ | $$  \ $$| $$  \ $$| $$| $$| $$ /$$$$$$$| $$  \ $$
| $$      | $$  \  $$$/  | $$  | $$| $$  | $$| $$| $$| $$| $$__  $$| $$  | $$
| $$      | $$   \  $/   | $$  | $$| $$  | $$| $$|  $$$$$$/|  $$$$$$$| $$  | $$
|__/      |__/    \_/    |__/  |__/|__/  |__/|__/ \______/ \_______/|__/  |__/
ASCII
printf '%sPixelwate%sDE%s  Debian Live ISO setup\n\n' "$ORANGE" "$GRAY" "$RESET"
printf 'This downloads build prerequisites and creates a VM-first live ISO.\n'
printf 'It does not install PixelwateDE to a disk or change boot settings.\n\n'
printf 'Before downloading, choose [C] Customize or [D] use defaults [C]: '
read -r choice
choice="${choice:-C}"

DISPLAY_MODE="800x640"
KEYBOARD_LAYOUT="us"
OUTPUT_PATH="$DEFAULT_OUTPUT"
case "${choice,,}" in
    c)
        printf '\nDisplay resolution:\n'
        printf '  1) 800x640 (default)\n  2) 1024x768\n  3) 1280x720\n'
        printf 'Choose [1]: '
        read -r resolution_choice
        case "${resolution_choice:-1}" in
            1) DISPLAY_MODE="800x640" ;;
            2) DISPLAY_MODE="1024x768" ;;
            3) DISPLAY_MODE="1280x720" ;;
            *) echo "Invalid resolution choice." >&2; exit 1 ;;
        esac

        printf '\nKeyboard layout:\n'
        printf '  1) us (default)\n  2) gb\n  3) de\n'
        printf 'Choose [1]: '
        read -r keyboard_choice
        case "${keyboard_choice:-1}" in
            1) KEYBOARD_LAYOUT="us" ;;
            2) KEYBOARD_LAYOUT="gb" ;;
            3) KEYBOARD_LAYOUT="de" ;;
            *) echo "Invalid keyboard choice." >&2; exit 1 ;;
        esac

        printf '\nISO output path [%s]: ' "$DEFAULT_OUTPUT"
        read -r selected_output
        if [[ -n "$selected_output" ]]; then
            OUTPUT_PATH="$selected_output"
            if [[ "$OUTPUT_PATH" != /* ]]; then
                OUTPUT_PATH="${PROJECT_DIR}/${OUTPUT_PATH}"
            fi
        fi
        ;;
    d)
        ;;
    q)
        echo "Cancelled."
        exit 0
        ;;
    *)
        echo "Choose C, D, or Q." >&2
        exit 1
        ;;
esac

while [[ -e "$OUTPUT_PATH" || -L "$OUTPUT_PATH" ]]; do
    printf 'Output already exists: %s\nChoose a new absolute output path (or Q to quit): ' "$OUTPUT_PATH"
    read -r selected_output
    if [[ "${selected_output,,}" == q || -z "$selected_output" ]]; then
        echo "Cancelled without downloading anything."
        exit 0
    fi
    OUTPUT_PATH="$selected_output"
    if [[ "$OUTPUT_PATH" != /* ]]; then
        OUTPUT_PATH="${PROJECT_DIR}/${OUTPUT_PATH}"
    fi
done

if (( EUID != 0 )) && ! command -v sudo >/dev/null 2>&1; then
    echo "Install sudo or run this program as root to download build prerequisites." >&2
    exit 1
fi

cat <<EOF

Customize summary
  Display:  ${DISPLAY_MODE}x32
  Keyboard: ${KEYBOARD_LAYOUT}
  ISO file: ${OUTPUT_PATH}

The installer will download: build-essential, rustc, libcrypt-dev,
live-build, debootstrap, xorriso, squashfs-tools, mtools, grub-pc-bin,
and grub-efi-amd64-bin.
EOF
printf '\nThis makes system-level package changes; the installer will not roll them back.\n'
printf 'Confirmation 1/2: type INSTALL to download and install the listed prerequisites: '
read -r confirm_install
if [[ "${confirm_install,,}" != install ]]; then
    echo "Cancelled without downloading anything."
    exit 0
fi

printf 'Confirmation 2/2: type BUILD to create the ISO at %s: ' "$OUTPUT_PATH"
read -r confirm_build
if [[ "${confirm_build,,}" != build ]]; then
    echo "Cancelled; prerequisites were not downloaded."
    exit 0
fi

if (( EUID == 0 )); then
    APT_GET=(apt-get)
else
    APT_GET=(sudo apt-get)
fi
"${APT_GET[@]}" update
"${APT_GET[@]}" install -y --no-install-recommends \
    build-essential rustc libcrypt-dev live-build debootstrap xorriso \
    squashfs-tools mtools grub-pc-bin grub-efi-amd64-bin

BUILD_ENV=(
    "PIXELWATEDE_DISPLAY_MODE=${DISPLAY_MODE}"
    "PIXELWATEDE_KEYBOARD_LAYOUT=${KEYBOARD_LAYOUT}"
    "OUTPUT=${OUTPUT_PATH}"
)
if (( EUID == 0 )); then
    env "${BUILD_ENV[@]}" /bin/bash "${PROJECT_DIR}/build_debian_live.sh"
else
    sudo env "${BUILD_ENV[@]}" /bin/bash "${PROJECT_DIR}/build_debian_live.sh"
fi

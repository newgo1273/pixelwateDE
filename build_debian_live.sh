#!/bin/bash
if [ -z "${BASH_VERSION:-}" ]; then
    if [ -x /bin/bash ]; then
        exec /bin/bash "$0" "$@"
    fi
    echo "This build requires Bash at /bin/bash; install Bash or invoke it with /bin/bash." >&2
    exit 127
fi

set -euo pipefail

PROJECT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
OUTPUT_PATH="${OUTPUT:-${PROJECT_DIR}/MN2D-Debian-Live.iso}"
case "$OUTPUT_PATH" in
    /*) ;;
    *) OUTPUT_PATH="${PWD}/${OUTPUT_PATH}" ;;
esac

if [ "$(id -u)" -ne 0 ]; then
    echo "Build this Debian Live image as root (for example: sudo make iso)." >&2
    exit 1
fi

CC="${CC:-gcc}"
AR="${AR:-ar}"
RUSTC="${RUSTC:-rustc}"
DISPLAY_MODE="${PIXELWATEDE_DISPLAY_MODE:-800x640}"
KEYBOARD_LAYOUT="${PIXELWATEDE_KEYBOARD_LAYOUT:-us}"

if [[ ! "$DISPLAY_MODE" =~ ^([0-9]{3,4})x([0-9]{3,4})$ ]]; then
    echo "Invalid display mode: ${DISPLAY_MODE} (expected WIDTHxHEIGHT)." >&2
    exit 1
fi
DISPLAY_WIDTH="${BASH_REMATCH[1]}"
DISPLAY_HEIGHT="${BASH_REMATCH[2]}"
if (( DISPLAY_WIDTH < 320 || DISPLAY_HEIGHT < 240 ||
      DISPLAY_WIDTH > 8192 || DISPLAY_HEIGHT > 8192 )); then
    echo "Display mode must be between 320x240 and 8192x8192." >&2
    exit 1
fi
case "$KEYBOARD_LAYOUT" in
    us|gb|de) ;;
    *)
        echo "Unsupported keyboard layout: ${KEYBOARD_LAYOUT} (choose us, gb, or de)." >&2
        exit 1
        ;;
esac

for command in lb xorriso "$CC" "$AR" "$RUSTC"; do
    if ! command -v "$command" >/dev/null 2>&1; then
        echo "Missing required command: ${command}" >&2
        echo "Install the Debian packages listed in README.md, then retry." >&2
        exit 1
    fi
done

if [ -e "$OUTPUT_PATH" ] || [ -L "$OUTPUT_PATH" ]; then
    echo "Refusing to overwrite existing image: ${OUTPUT_PATH}" >&2
    echo "Set OUTPUT to a new path if you want to keep both images." >&2
    exit 1
fi

mkdir -p "$(dirname -- "$OUTPUT_PATH")"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/mn2-debian-live.XXXXXX")"
trap 'rm -rf -- "$WORK_DIR"' EXIT

cp -a "${PROJECT_DIR}/debian-live/config" "${WORK_DIR}/config"
INCLUDES="${WORK_DIR}/config/includes.chroot"
MN2_STAGE="${INCLUDES}/mn2"
BUILD_DIR="${WORK_DIR}/mn2-build"
mkdir -p "${MN2_STAGE}/apps" "${MN2_STAGE}/wmde" "${BUILD_DIR}"
cp -a "${PROJECT_DIR}/rootfs/mn2/config" "${MN2_STAGE}/config"
printf '%s\n' "PixelwateDE 1.0 Rocket" > "${MN2_STAGE}/config/build-id"
sed -i "s/^DISPLAY_MODE=.*/DISPLAY_MODE=${DISPLAY_MODE}/" "${MN2_STAGE}/config/display.conf"

CFLAGS=(-std=c99 -O2 -Wall -Wextra -I"${PROJECT_DIR}/kernel/hal")
"$CC" "${CFLAGS[@]}" -c "${PROJECT_DIR}/kernel/hal/hal_fb0.c" -o "${BUILD_DIR}/hal_fb0.o"
"$CC" "${CFLAGS[@]}" -c "${PROJECT_DIR}/kernel/hal/hal_ps2.c" -o "${BUILD_DIR}/hal_ps2.o"
"$CC" "${CFLAGS[@]}" -c "${PROJECT_DIR}/kernel/hal/hal_cursor.c" -o "${BUILD_DIR}/hal_cursor.o"
"$AR" rcs "${BUILD_DIR}/libmn2hal.a" \
    "${BUILD_DIR}/hal_fb0.o" "${BUILD_DIR}/hal_ps2.o" "${BUILD_DIR}/hal_cursor.o"

"$RUSTC" --edition=2021 --test "${PROJECT_DIR}/wmde/pixewate/model.rs" \
    -o "${BUILD_DIR}/pixewate-model-tests"
"${BUILD_DIR}/pixewate-model-tests"
"$RUSTC" --edition=2021 -C opt-level=s -C panic=abort \
    "${PROJECT_DIR}/wmde/pixewate/pixewate.rs" \
    -L "native=${BUILD_DIR}" -l static=mn2hal -l util \
    -o "${MN2_STAGE}/wmde/pixewate"

apps=(
    mn2-phi mn2-files mn2-term preep-task mn2-top mn2-sysmon mn2-eth
    mn2-wifi mn2-disk mn2-pkgui mn2-settings mn2-paint mn2-login mn2-lock
)
for app in "${apps[@]}"; do
    extra_libs=(-lutil)
    case "$app" in
        mn2-login|mn2-lock) extra_libs=(-lcrypt -lutil) ;;
        mn2-term) extra_libs=(-lutil) ;;
    esac
    "$CC" "${CFLAGS[@]}" "${PROJECT_DIR}/apps/${app}.c" \
        "${BUILD_DIR}/libmn2hal.a" "${extra_libs[@]}" \
        -o "${MN2_STAGE}/apps/${app}"
done

for script in mn2-oobe mn2-session mn2-logout mn2-switch-de mn2-res; do
    install -m 0755 "${PROJECT_DIR}/apps/${script}.sh" "${MN2_STAGE}/apps/${script}"
done
install -m 0755 "${PROJECT_DIR}/apps/exploration.sh" "${MN2_STAGE}/apps/exploration"
install -m 0755 "${PROJECT_DIR}/apps/expidition.sh" "${MN2_STAGE}/apps/expidition"
install -m 0755 "${PROJECT_DIR}/debian-live/config/includes.chroot/usr/local/sbin/mn2-pixewate-start" \
    "${INCLUDES}/usr/local/sbin/mn2-pixewate-start"
install -m 0755 "${PROJECT_DIR}/tools/pixelwate-de" \
    "${INCLUDES}/usr/local/bin/pixelwate-de"
chmod 0755 "${INCLUDES}/etc/skel/.xinitrc"

mkdir -p "${INCLUDES}/usr/local/bin"
ln -s /mn2/apps/mn2-phi "${INCLUDES}/usr/local/bin/phi"
ln -s /mn2/apps/mn2-top "${INCLUDES}/usr/local/bin/top"
ln -s /mn2/apps/mn2-res "${INCLUDES}/usr/local/bin/mn2-res"
ln -s /mn2/apps/mn2-switch-de "${INCLUDES}/usr/local/bin/mn2-switch-de"

mkdir -p "${INCLUDES}/etc/systemd/system/graphical.target.wants"
ln -s ../mn2-pixewate.service \
    "${INCLUDES}/etc/systemd/system/graphical.target.wants/mn2-pixewate.service"
ln -sfn /lib/systemd/system/graphical.target \
    "${INCLUDES}/etc/systemd/system/default.target"
cd "$WORK_DIR"

lb config \
    --distribution trixie \
    --architectures amd64 \
    --binary-images iso-hybrid \
    --bootloaders grub-pc,grub-efi \
    --debian-installer none \
    --linux-flavours amd64 \
    --initramfs live-boot \
    --initsystem systemd \
    --archive-areas "main contrib non-free non-free-firmware" \
    --bootappend-live "boot=live components username=mn2 hostname=monolithic2ic locales=en_US.UTF-8 keyboard-layouts=${KEYBOARD_LAYOUT}" \
    --iso-application "Monolithic2ic OSOS Debian Live" \
    --iso-publisher "Monolithic2ic" \
    --iso-volume "MN2D DEBIAN LIVE" \
    --image-name "monolithic2ic-trixie-pixelwatede" \
    --memtest none

lb build

mapfile -t images < <(find "$WORK_DIR" -maxdepth 3 -type f -name '*.iso' -print)
if [ "${#images[@]}" -ne 1 ]; then
    echo "Expected one ISO from live-build, found ${#images[@]}." >&2
    exit 1
fi

if [ -e "$OUTPUT_PATH" ] || [ -L "$OUTPUT_PATH" ]; then
    echo "Refusing to overwrite image created during the build: ${OUTPUT_PATH}" >&2
    exit 1
fi
install -m 0644 "${images[0]}" "$OUTPUT_PATH"
echo "Debian Live image created: ${OUTPUT_PATH}"

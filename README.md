# PixelwateDE 1.0 "Rocket"

PixelwateDE is the tty-first framebuffer desktop from the Monolithic2ic project.

- **Release codenames:** PixelwateDE 1.0 is **Rocket**. Version 1.0.1, codename **broker**, is an installable GitHub pre-release for testing, not a final release. The planned sequence continues with 2.0 **Medkit**, 3.0 **Shuriken**, 4.0 **Banhammer**, and 5.0 **Skateboard**; versions 2.0–5.0 are not released yet.
- **Base:** Debian 13 (Trixie) Live, amd64, with Debian's Linux kernel, systemd and udev. Raspberry Pi installs use the separate 64-bit ARM Debian package.
- **Default desktop:** PixelwateDE, a Rust, CPU-rendered pixel desktop that starts directly on Linux tty1 without X11 or Wayland. Its Start menu, taskbar, draggable/minimizable windows, four workspaces, custom cursor, and bundled logo follow the orange-and-dark PixelwateDE design.
- **Built-in file manager:** Pile Manager opens from the desktop, Pixel Menu, or Welcome Guide. Browse Home, system, mount, media, and MN2 locations; open folders and read-only previews of small text files.
- **Welcome Guide:** Opens on the desktop at startup and introduces PixelwateDE, Pile Manager, and the workspace and keyboard shortcuts.
- **System Settings:** An Overview organizes the existing controls into Appearance and Display pages, reachable by clicking the section cards or using the tabs (Tab cycles sections). Appearance keeps the desktop background, accent color, and 16x16/32x32/48x48 pointer choices; Display keeps the resolution and first-run setup actions. Preferences are saved in `~/.config/mn2/pixewate.conf` and restored when PixelwateDE starts.
- **Pointer path:** The HAL prefers Linux evdev pointer devices, including absolute USB Tablet coordinates and relative PS/2/USB mouse motion, and falls back to `/dev/input/mice`. The image loads the HID, PS/2 and `mousedev` modules and grants the `mn2` user `input` access.
- **Display:** The existing framebuffer HAL requests the configured `800x640x32` mode when supported; the detected resolution is used for desktop layout.
- **Embedded apps:** Terminal and Phi Editor open as managed PixelwateDE windows and stay within the desktop. Terminal runs an interactive Bash shell in a pseudo-terminal inside its window; Phi edits and saves `~/untitled.c` with Ctrl+S. Pile Manager is also a native desktop window.
- **Other app launching:** Other existing MN2 apps still run as foreground framebuffer applications; PixelwateDE redraws its desktop when they exit.
- **TTY ownership:** PixelwateDE runs only on tty1, switches that VT into graphics mode, and participates in the Linux VT release/acquire handshake. It clears the framebuffer before yielding to another tty and redraws when tty1 is active again; tty3 remains a normal text console. The original console mode and terminal input settings are restored on exit.
- **PINE TREE companion:** PINE TREE (“Pixel is Not Emulator Texture oR External Exmulating”) is a separate GitHub application intended to show GUI apps as floating tabs on a TTY, and is planned as a preinstalled companion. This repository currently contains no PINE TREE source or distributable, so the Debian package cannot bundle it yet.
- **Graphical session:** systemd boots to the graphical target and starts PixelwateDE on tty1. If the framebuffer or pointer is unavailable, the launcher attempts the installed XFCE/Xorg recovery desktop on tty1.
- **Implementation:** The WMDE is Rust with no third-party Rust crates. It uses the existing C framebuffer/input HAL and statically links that HAL into the standalone desktop executable.
- **Licenses:** `GPL-2.0-only` (`kernel/`) | `MIT` (`wmde/`, `apps/`, `tools/`)

## Build the Debian/PixelwateDE ISO

On a Debian/Ubuntu amd64 build host with network access and several gigabytes free, run this bootstrapper from the complete PixelwateDE source tree:

```bash
bash install_pixelwatede.sh
```

It shows the orange Pixelwate / gray DE ASCII branding, offers customization before downloading build dependencies, then requires two explicit confirmations (`INSTALL` and `BUILD`) before installing packages or creating the live ISO. Customization currently covers framebuffer resolution, keyboard layout, and ISO output path. The default output is `MN2D-Debian-Live.iso`; existing files are never overwritten. This bootstrapper needs the project's source files alongside it; it does not fetch the project source or install PixelwateDE to a disk, and it does not modify boot settings.

For manual builds, install `build-essential rustc libcrypt-dev live-build debootstrap xorriso squashfs-tools mtools grub-pc-bin grub-efi-amd64-bin`, then run `sudo make iso`. The display mode and keyboard layout can also be set with `PIXELWATEDE_DISPLAY_MODE` and `PIXELWATEDE_KEYBOARD_LAYOUT`.

This is the only supported ISO build. `make legacy-iso` and direct `build_mn2.sh` invocation now stop with the replacement command because the retired `MN2D-SP` path boots the obsolete keyboard-oriented session. Existing ISO files are never removed or overwritten.

## Test and capture the desktop in a VM

The ISO is a live image; no bare-metal installation is needed for the first check. In VirtualBox, create a Linux 64-bit VM with 1–2 GiB RAM, attach `MN2D-Debian-Live.iso` as its optical disk, use the VMSVGA graphics controller with 3D acceleration disabled, and choose USB Tablet as its pointing device. Boot the VM and wait for PixelwateDE to appear on tty1. Open Pile Manager from its desktop icon or Pixel Menu to capture both the desktop and file-manager states. Use **Machine → Take Screenshot** in VirtualBox to save the screenshots for the user guide.

## Install PixelwateDE with apt

The `v1.0.1` broker prerelease provides Debian packages for amd64 and 64-bit ARM (`arm64`, for 64-bit Raspberry Pi OS/Debian). Use the asset matching the system architecture:

```bash
# PC/amd64:
wget -O pixelwatede.deb https://github.com/newgo1273/pixelwateDE/releases/download/v1.0.1/pixelwatede_1.0-5_amd64.deb
# Raspberry Pi/arm64:
wget -O pixelwatede.deb https://github.com/newgo1273/pixelwateDE/releases/download/v1.0.1/pixelwatede_1.0-5_arm64.deb
sudo apt install ./pixelwatede.deb
```

This `v1.0.1` broker pre-release remains downloadable while it is being tested; it packages the PixelwateDE 1.0 ("Rocket") product. The package installs Pile Manager, the existing MN2 apps, the `pixelwate-de` updater, and the tty1 systemd service. After installation, check for and install a newer GitHub Release (including prereleases) with:

```bash
sudo pixelwate-de update
```

Use `pixelwate-de --help` to see the available command and `pixelwate-de --version` (or `-v`) to show the installed version. The updater compares Debian package versions, verifies the downloaded release asset against GitHub's SHA-256 digest, and uses apt to install a newer release. It reports when the installed package is already current. It does not add a third-party apt repository or silently run in the background. The updater is included in the live image too; on other systems install `curl`, `python3`, and `ca-certificates` if they are missing.

The package does not enable or start the desktop automatically. To launch it, switch to another tty (for example `Ctrl+Alt+F2`) and run:

```bash
sudo systemctl enable --now "pixelwatede@$(id -un).service"
```

The service runs as the named existing user, takes over tty1, and receives the `video` and `input` supplementary groups. The host must provide a working `/dev/fb0` framebuffer and a readable pointer device. Stop the service from another tty with `sudo systemctl disable --now "pixelwatede@$(id -un).service"`.

The existing XFCE recovery route is available on tty2 with `Ctrl+Alt+F2`; log in as `mn2` with password `live`, then run:

```bash
sudo systemctl stop mn2-pixewate
startx
```


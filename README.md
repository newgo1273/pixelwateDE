# PixelwateDE

PixelwateDE is an experimental desktop environment for Debian-based Linux. It is designed to run directly on a Linux virtual terminal (TTY) and draw to the framebuffer, without requiring X11 or Wayland for its primary desktop session. The project is part of Monolithic2ic and is packaged as a Debian Live ISO and Debian packages.

The live ISO build currently targets Debian 13 (Trixie) on amd64. Debian package metadata supports amd64 and arm64. The product codename in the source is 1.0 "Rocket"; the current Debian package version is 1.0-7.

## Development status

**PixelwateDE is in active development, has many bugs, and is not production-ready. Its functionality is incomplete and has not been fully verified.** Expect unstable or unfinished behavior. Test it in a virtual machine before considering use on physical hardware.

## What is included

- A Rust desktop program that uses the project's C framebuffer and input hardware abstraction layer.
- Existing MN2 applications and Pile Manager.
- The `pixelwate-de` command-line updater.
- A systemd service template for running the desktop on tty1 as an existing user.

The Debian package does not enable or start the desktop service automatically.

## Build the Debian Live ISO

Build on a Debian or Ubuntu amd64 host with network access, several gigabytes of free space, and the complete source tree. The interactive bootstrapper checks for the required project files, offers display-resolution and keyboard-layout options, and requests confirmation before installing build dependencies and creating the ISO:

```bash
bash install_pixelwatede.sh
```

The default output is `MN2D-Debian-Live.iso`. The build refuses to overwrite an existing image. It creates a live image; it does not install PixelwateDE to a disk or change the host's boot settings.

For a manual build, install the required packages and run the supported Make target:

```bash
sudo apt install build-essential rustc libcrypt-dev live-build debootstrap \
  xorriso squashfs-tools mtools grub-pc-bin grub-efi-amd64-bin
sudo make iso
```

Set `PIXELWATEDE_DISPLAY_MODE` and `PIXELWATEDE_KEYBOARD_LAYOUT` to customize the display mode and keyboard layout. The build script accepts `us`, `gb`, or `de` keyboard layouts and validates the display dimensions. Set `OUTPUT` to choose a different ISO output path.

To build the Debian package from the source tree, install its declared build dependencies and run:

```bash
make deb
```

The legacy `make legacy-iso` target is disabled; use `sudo make iso`.

## Try the ISO in a virtual machine

Boot `MN2D-Debian-Live.iso` in a VM before testing on physical hardware. The project documentation uses VirtualBox with the VMSVGA graphics controller, 3D acceleration disabled, and USB Tablet as the pointing device.

## Install a Debian package

The current source package version is `1.0-7`. A source version update does not publish a release: use these links only if the corresponding `1.0-7` assets have been published under the `v1.0.1` broker prerelease.

```bash
# PC/amd64:
wget -O pixelwatede.deb https://github.com/newgo1273/pixelwateDE/releases/download/v1.0.1/pixelwatede_1.0-7_amd64.deb
# Raspberry Pi/arm64:
wget -O pixelwatede.deb https://github.com/newgo1273/pixelwateDE/releases/download/v1.0.1/pixelwatede_1.0-7_arm64.deb
sudo apt install ./pixelwatede.deb
```

The package provides a service template but does not start it during installation. To enable the service for your current user, switch to another TTY and run:

```bash
sudo systemctl enable --now "pixelwatede@$(id -un).service"
```

The service takes over tty1 and requires a working `/dev/fb0` framebuffer and a readable pointer device. Stop it from another TTY with:

```bash
sudo systemctl disable --now "pixelwatede@$(id -un).service"
```

## Check for package updates

For an installed Debian package, check for and install a newer package published in GitHub Releases with:

```bash
sudo pixelwate-de update
```

The updater requires root privileges, supports amd64 and arm64, checks the release package's SHA-256 digest, and uses apt to install a newer version. It does not configure a third-party apt repository or update in the background. On systems missing them, install `curl`, `python3`, and `ca-certificates` first. Run `pixelwate-de --help` for usage or `pixelwate-de --version` to display the installed product and package version.

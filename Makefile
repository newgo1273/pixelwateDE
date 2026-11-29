# PixelwateDE 1.0 "Rocket" Top-Level Makefile
.PHONY: all kernel iso deb legacy-iso repo clean

all: iso

kernel:
	$(MAKE) -C kernel

repo:
	bash tools/mn2-gen-392-repo.sh rootfs/var/cache/mn2-repo

iso:
	/bin/bash build_debian_live.sh

deb:
	dpkg-buildpackage -us -uc -b

legacy-iso:
	@printf '%s\n' 'The legacy MN2D-SP build is disabled.' 'Use the supported graphical build: sudo make iso' >&2; exit 1

clean:
	$(MAKE) -C kernel clean
	rm -f rootfs/boot/initrd-mn2.img

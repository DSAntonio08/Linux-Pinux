# Makefile - top-level build for Linux-Pinux (SPL, stage 2 bootloader, DTB, and on Linux: zImage)
#
# make            build everything supported on this OS (all 4 images on Linux; SPL + stage 2 + DTB on macOS)
# make bootloader build SPL (bootloader/spl/build/spl-boot.bin) and stage 2 (bootloader/build/bl-boot.bin)
# make dtb        build device tree blob (kernel/build/olivepi.dtb)
# make zimage     build Linux kernel (kernel/build/linux/arch/arm/boot/zImage, Linux only)
# make clean      clean build outputs in bootloader/ and kernel/ (keeps kernel tarball + unpacked source)
# make distclean  also delete downloaded kernel tarball and unpacked source

UNAME_S := $(shell uname -s)

.PHONY: all bootloader dtb zimage clean distclean

ifeq ($(UNAME_S),Linux)
all: bootloader dtb zimage
else
all: bootloader dtb
	@echo "Note: skipping zImage on $(UNAME_S) (Linux only; download zImage from GitHub Releases)."
endif

bootloader:
	$(MAKE) -C bootloader

dtb:
	$(MAKE) -C kernel

zimage:
	@test "$(UNAME_S)" = "Linux" || (echo "Error: zimage can only be built on Linux (macOS filesystem is case-insensitive)." >&2; exit 1)
	$(MAKE) -C kernel zimage

clean:
	$(MAKE) -C bootloader clean
	$(MAKE) -C kernel clean

distclean:
	$(MAKE) -C bootloader clean
	$(MAKE) -C kernel distclean

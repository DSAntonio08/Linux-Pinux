# Makefile - top level: builds everything with one "make", writes the microSD card with "make flash"
#
# make            bootloader/ (SPL + stage 2), kernel/ (DTB), and on Linux: zImage
# make bootloader SPL + stage 2 only
# make dtb        device tree blob only (kernel/build/olivepi.dtb)
# make zimage     Linux kernel only (kernel/build/linux/arch/arm/boot/zImage, Linux only)
# make clean      clean build outputs in bootloader/ and kernel/
# make distclean  also deletes kernel/'s download + unpacked source
# make flash      builds first, then tools/mkcard (from tools/mkcard.rs) asks for the card and writes all 4 images
#
# Never "sudo make": the build files would belong to root. Only mkcard runs with sudo (it writes to the card).

UNAME_S := $(shell uname -s)

# all names here are actions, not files. bootloader/ and kernel/ exist as folders, without .PHONY make
# would say "up to date" and do nothing
.PHONY: all bootloader kernel dtb zimage clean distclean flash

ifeq ($(UNAME_S),Linux)
all: bootloader dtb zimage
else
all: bootloader dtb
	@echo "Note: skipping zImage on $(UNAME_S) (Linux only; download zImage from GitHub Releases)."
endif

# $(MAKE) = the make that's running now, passes -j, -n, ... on to the Makefile in the folder
bootloader:
	$(MAKE) -C bootloader

kernel: dtb

dtb:
	$(MAKE) -C kernel

zimage:
	@test "$(UNAME_S)" = "Linux" || (echo "Error: zimage can only be built on Linux (macOS filesystem is case-insensitive)." >&2; exit 1)
	$(MAKE) -C kernel zimage

clean:
	$(MAKE) -C bootloader clean
	$(MAKE) -C kernel clean

distclean: clean
	$(MAKE) -C kernel distclean

# one file, only the standard library, so rustc alone is enough (no cargo). Without --edition rustc uses 2015
tools/mkcard: tools/mkcard.rs
	rustc --edition 2021 -O $< -o $@

# the tool is built as me, only running it gets sudo
flash: all tools/mkcard
	sudo tools/mkcard

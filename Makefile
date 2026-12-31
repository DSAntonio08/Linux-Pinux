# Makefile - top level: builds everything with one "make", writes the microSD card with "make flash"
#
# make            bootloader/ (SPL + stage 2), kernel/ (DTB), and on Linux: init/ and zImage
# make bootloader SPL + stage 2 only
# make dtb        device tree blob only (kernel/build/olivepi.dtb)
# make init       my init program (PID 1) only (init/build/init)
# make busy       busybox (shell + commands) only (busybox/build/busybox, Linux only, not part of plain make)
# make zimage     Linux kernel only (kernel/build/linux/arch/arm/boot/zImage, Linux only)
# make clean      clean build outputs in bootloader/, kernel/ and init/
# make distclean  also deletes kernel/'s download + unpacked source
# make flash      builds first, then tools/mkcard (from tools/mkcard.rs) asks for the card and writes all 4 images
#                 (Linux: builds busybox too and copies init + busybox onto the ext4 partition)
#
# Never "sudo make": the build files would belong to root. Only mkcard runs with sudo (it writes to the card).

UNAME_S := $(shell uname -s)

# all names here are actions, not files. bootloader/, kernel/ and init/ exist as folders, without .PHONY make
# would say "up to date" and do nothing
.PHONY: all bootloader kernel dtb init busy zimage clean distclean flash

ifeq ($(UNAME_S),Linux)
all: bootloader dtb init zimage
# mkcard copies busybox too, but only on Linux (the Mac can't build it and can't mount ext4)
flash: busy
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

init:
	$(MAKE) -C init

busy:
	$(MAKE) -C busybox

zimage:
	@test "$(UNAME_S)" = "Linux" || (echo "Error: zimage can only be built on Linux (macOS filesystem is case-insensitive)." >&2; exit 1)
	$(MAKE) -C kernel zimage

clean:
	$(MAKE) -C bootloader clean
	$(MAKE) -C kernel clean
	$(MAKE) -C init clean

distclean: clean
	$(MAKE) -C kernel distclean

# one file, only the standard library, so rustc alone is enough (no cargo). Without --edition rustc uses 2015
tools/mkcard: tools/mkcard.rs
	rustc --edition 2021 -O $< -o $@

# the tool is built as me, only running it gets sudo
flash: all tools/mkcard
	sudo tools/mkcard

# Makefile - top level: builds everything with one "make", writes the microSD card with "make flash"
#
# make            bootloader/ (SPL + stage 2) and kernel/ (DTB)
# make clean      clean in both
# make distclean  also deletes kernel/'s download + unpacked source
# make flash      builds first, then tools/mkcard (from tools/mkcard.rs) asks for the card and writes all 4 images
#
# Never "sudo make": the build files would belong to root. Only mkcard runs with sudo (it writes to the card).

# all names here are actions, not files. bootloader/ and kernel/ exist as folders, without .PHONY make
# would say "up to date" and do nothing
.PHONY: all bootloader kernel clean distclean flash

all: bootloader kernel

# $(MAKE) = the make that's running now, passes -j, -n, ... on to the Makefile in the folder
bootloader:
	$(MAKE) -C bootloader

kernel:
	$(MAKE) -C kernel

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

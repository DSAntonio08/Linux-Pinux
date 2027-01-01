# Makefile - builds busybox for the board: one static ARM program with a shell (sh) + ls, cat, mount, ps, dmesg, ...
#
# On the board it's /bin/busybox, and /bin/sh, /bin/ls, ... are links to it: it looks at the name it was started with.
#
#   dl/busybox-<version>.tar.bz2   download from busybox.net, checked against BUSYBOX_SHA256
#   busybox-<version>/             the unpacked source, gets built in there
#   build/busybox                  the result
# All three are in .gitignore. In git: this file + olivepi_defconfig
#
# make            build/busybox (downloads + unpacks first if needed)
# make clean      deletes build/ and the compiled files in the source folder
# make distclean  also deletes the download and the unpacked source (like a fresh clone)
#
# olivepi_defconfig = busybox's defconfig + 2 changes. It's the full config, busybox has no savedefconfig:
#   CONFIG_STATIC on    libc goes into the program, because there's no libc on the board
#   CONFIG_TC off       network traffic tool, doesn't compile with newer kernel headers
# To change it: make menuconfig or edit .config in the source folder, then copy .config back to olivepi_defconfig
#
# Linux only. Needs: curl, sha256sum, tar, bzip2, gcc for the PC + an ARM Linux gcc with a static libc (libc.a)

# ---- which busybox ----
# newest version marked "stable" on 2026-12-31.
# To change the version: change both lines (checksum: same URL + .sha256)
BUSYBOX_VERSION = 1.36.1
BUSYBOX_SHA256 = b8cc24c9574d809e7279c3be349795c5d5ceb6fdf19ca709f80cde50e47de314

BUSYBOX_URL = https://busybox.net/downloads/busybox-$(BUSYBOX_VERSION).tar.bz2
BUSYBOX_TAR = dl/busybox-$(BUSYBOX_VERSION).tar.bz2
BUSYBOX_DIR = busybox-$(BUSYBOX_VERSION)
# empty file, made after unpacking: tells make the source is there (make can't use a folder's date for this)
STAMP = $(BUSYBOX_DIR)/.unpacked

# ---- compiler ----
# takes the first ARM Linux gcc it finds, same list as in kernel/Makefile. Own choice: make BUSYBOX_CROSS=...
CROSS_CANDIDATES = arm-linux-gnueabihf- armv7a-unknown-linux-gnueabihf- arm-none-linux-gnueabihf- arm-linux-gnu-
BUSYBOX_CROSS ?= $(firstword $(foreach p,$(CROSS_CANDIDATES),$(if $(shell command -v $(p)gcc 2>/dev/null),$(p))))

# calls busybox's own Makefile
BUSYBOX_MAKE = $(MAKE) -C $(BUSYBOX_DIR) ARCH=arm CROSS_COMPILE=$(BUSYBOX_CROSS)

.PHONY: all clean distclean
# if a command fails, delete the half-made target, so the next make doesn't think it's done
.DELETE_ON_ERROR:

all: build/busybox

dl build:
	mkdir -p $@

# ---- step 1: download + checksum ----
$(BUSYBOX_TAR): | dl
	curl -L --fail -o $@ $(BUSYBOX_URL)
	echo "$(BUSYBOX_SHA256)  $@" | sha256sum -c -

# ---- step 2: unpack ----
$(STAMP): $(BUSYBOX_TAR)
	tar xf $<
	touch $@

# ---- step 3: build ----
# oldconfig checks .config and asks about options that aren't in it, yes "" presses Enter = default
build/busybox: olivepi_defconfig $(STAMP) | build
	@test -n "$(BUSYBOX_CROSS)" || (echo "Error: no ARM Linux cross-compiler found. Install one or pass BUSYBOX_CROSS=..." >&2; exit 1)
	cp olivepi_defconfig $(BUSYBOX_DIR)/.config
	yes "" | $(BUSYBOX_MAKE) oldconfig
	$(BUSYBOX_MAKE) -j$$(nproc)
	cp $(BUSYBOX_DIR)/busybox $@

clean:
	rm -rf build
	if [ -f $(STAMP) ]; then $(BUSYBOX_MAKE) clean; fi

# back to a fresh clone: next make downloads again
distclean:
	rm -rf build dl $(BUSYBOX_DIR)

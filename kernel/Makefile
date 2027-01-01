# Makefile - builds the OlivePi device tree blob (olivepi.dts -> build/olivepi.dtb) and, on Linux, the kernel (make zimage)
#
# olivepi.dts #includes the kernel's T113 files, so the first make downloads the kernel source (version + checksum below):
#   dl/linux-<version>.tar.xz   download from kernel.org, checked against LINUX_SHA256 (from kernel.org's sha256sums.asc)
#   linux-<version>/            only the 4 folders the DTS needs, not the whole kernel. make zimage unpacks all of it
#                               (the full tree breaks on macOS: some file names differ only in upper/lower case)
#   build/olivepi.dtb           the result
#   build/linux/arch/arm/boot/zImage   the kernel (make zimage)
# All of them are in .gitignore. Every step only runs if its result is missing, so after the first make it only compiles.
#
# Two steps per build: arm-none-eabi-cpp resolves the #includes and #defines (dtc can't), dtc turns the text into the blob
#
# make            build/olivepi.dtb (downloads + unpacks first if needed)
# make zimage     the kernel, Linux only (downloads + unpacks the full source first if needed)
# make clean      deletes build/
# make distclean  also deletes the download and the unpacked source (like a fresh clone)
#
# Flash: sudo dd if=build/olivepi.dtb of=/dev/<sd-card> bs=1024 seek=1536   (1.5 MiB, stage 2 loads it to 0x47F00000)
# Needs: curl, sha256sum, tar, dtc (Mac: brew install dtc, Gentoo: emerge sys-apps/dtc), arm-none-eabi-cpp (comes with the Arm GNU toolchain)
# The kernel (zImage) must be built from the SAME version, the DTB and the kernel belong together.
# make zimage builds it with olivepi_defconfig (sunxi_defconfig + my changes), on Linux only (macOS can't unpack the full
# tree). Needs an ARM Linux gcc, found automatically or set with KERNEL_CROSS=...
# Flash: sudo dd if=build/linux/arch/arm/boot/zImage of=/dev/<sd-card> bs=1024 seek=2048   (2 MiB, stage 2 loads it to 0x42000000)
#
# How a rule works:
#   target: prerequisites | order-only prerequisites
#   <TAB>command
# make runs the commands only if the target file is missing or older than one of its prerequisites.
# Order-only (after the |): must exist first, but its date doesn't matter (used for folders: a folder's date changes
# every time a file inside it changes, which would make everything rebuild for no reason).
# Inside a command: $@ = the target, $< = the first prerequisite.

# ---- which kernel ----
# newest longterm (LTS) version on 2026-12-01: gets bug fixes for years, checked olivepi.dts against it.
# To change the version: change both lines (checksum from https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc)
LINUX_VERSION = 6.18.66
LINUX_SHA256 = ec20b4abccab56c0656ae93aa869d650b3436edb6a88cf557b66fb44911811a9

# cdn.kernel.org = kernel.org's download server. v6.x = folder for all 6.x versions
LINUX_URL = https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$(LINUX_VERSION).tar.xz
LINUX_TAR = dl/linux-$(LINUX_VERSION).tar.xz
# every file in the tarball starts with this folder name, so tar unpacks into it
LINUX_DIR = linux-$(LINUX_VERSION)

# ---- which parts of it ----
# the only parts of the kernel source the DTS needs:
#   arch/arm/boot/dts/allwinner     device trees of all 32-bit ARM Allwinner chips + boards. Used: sun8i-t113s.dtsi,
#                                   the ARM part of the T113 (2x Cortex-A7, GIC interrupt controller, ARM timer, PMU)
#   arch/riscv/boot/dts/allwinner   device trees of the RISC-V Allwinner chips (D1, D1s). The T113 has the same
#                                   peripherals as the D1s, only other CPUs, so Linux describes them once, here:
#                                   sunxi-d1s-t113.dtsi (UARTs, pins, clocks, SD, ...), sunxi-d1-t113.dtsi (extras)
#   include/dt-bindings             headers with #defines like CLK_BUS_UART1, GIC_SPI, IRQ_TYPE_LEVEL_HIGH.
#                                   Not addresses like t113_regs.h: IDs that the device tree and the Linux driver agree on
#   scripts/dtc/include-prefixes    only links (riscv -> arch/riscv/boot/dts, dt-bindings -> include/dt-bindings, ...),
#                                   so #include <riscv/...> and <dt-bindings/...> are found with one -I
DT_DIRS = arch/arm/boot/dts/allwinner arch/riscv/boot/dts/allwinner include/dt-bindings scripts/dtc/include-prefixes
# empty file, made after unpacking: tells make the folders are there (make can't use a folder's date for this)
DT_STAMP = $(LINUX_DIR)/.dt-unpacked

FULL_STAMP = $(LINUX_DIR)/.unpacked
KERNEL_CROSS_CANDIDATES = arm-linux-gnueabihf- armv7a-unknown-linux-gnueabihf- arm-none-linux-gnueabihf- arm-linux-gnu-
KERNEL_CROSS ?= $(firstword $(foreach p,$(KERNEL_CROSS_CANDIDATES),$(if $(shell command -v $(p)gcc 2>/dev/null),$(p))))

# ---- tools ----
# the C preprocessor of my ARM toolchain (same one gcc runs before compiling). Which cpp doesn't matter much here,
# it only does text work, but this one is already installed and behaves the same on the Mac and on Linux
CROSS = arm-none-eabi-
# -nostdinc                 don't look in the C system include folders, only in the -I folders
# -undef                    no predefined macros (a preprocessor on Linux predefines e.g. linux = 1, which would turn
#                           every "linux" in the text into "1")
# -D__DTS__                 the kernel's own build defines it too, so a header can tell it's read by a device tree, not C
# -x assembler-with-cpp     treat the file as "not C": keeps lines like "/dts-v1/;" and "#address-cells" untouched
#                           (same flags as the kernel's own build)
# -I .../allwinner          where #include "sun8i-t113s.dtsi" is found
# -I .../include-prefixes   where #include <riscv/...> and <dt-bindings/...> are found (through the links)
CPPFLAGS = -nostdinc -undef -D__DTS__ -x assembler-with-cpp -I $(LINUX_DIR)/arch/arm/boot/dts/allwinner -I $(LINUX_DIR)/scripts/dtc/include-prefixes

# these targets are names, not files (otherwise a file called "clean" would stop "make clean" from running)
.PHONY: all zimage clean distclean
# if a command fails, delete the half-made target, so the next make doesn't think it's done
.DELETE_ON_ERROR:

# first target = what a plain "make" builds
all: build/olivepi.dtb

# make a folder if it doesn't exist (-p: no error if it does)
dl build:
	mkdir -p $@

# ---- step 1: download + checksum ----
# curl -L: follow redirects, --fail: exit with an error on a server error (404, ...) instead of saving the error page
# sha256sum -c: reads "<checksum>  <file>" from the echo and compares. A wrong checksum (broken or tampered download)
# stops make, and .DELETE_ON_ERROR deletes the file, so the next make downloads it again
$(LINUX_TAR): | dl
	curl -L --fail -o $@ $(LINUX_URL)
	echo "$(LINUX_SHA256)  $@" | sha256sum -c -

# ---- step 2: unpack only the 4 folders ----
# tar xf <archive> <paths>: unpack only these paths. $(addprefix ...) puts "linux-6.18.66/" in front of each folder
# in DT_DIRS, because that's how the paths are called inside the tarball. touch makes the empty stamp file
$(DT_STAMP): $(LINUX_TAR)
	tar xf $< $(addprefix $(LINUX_DIR)/,$(DT_DIRS))
	touch $@

$(FULL_STAMP): $(LINUX_TAR)
	tar xf $<
	touch $@

# ---- step 3: preprocessor ----
# pastes all #included files into one text file and replaces the #define names with their numbers.
# Runs again when olivepi.dts changes or the source was unpacked again
build/olivepi.pre.dts: olivepi.dts $(DT_STAMP) | build
	$(CROSS)cpp $(CPPFLAGS) $< -o $@

# ---- step 4: device tree compiler ----
# -I dts: input is text, -O dtb: output is the blob
build/olivepi.dtb: build/olivepi.pre.dts
	dtc -I dts -O dtb -o $@ $<

zimage: build/linux/arch/arm/boot/zImage

build/linux/arch/arm/boot/zImage: olivepi_defconfig $(FULL_STAMP)
	@test -n "$(KERNEL_CROSS)" || (echo "Error: no ARM Linux cross-compiler found. Install one or pass KERNEL_CROSS=..." >&2; exit 1)
	mkdir -p build/linux
	cp olivepi_defconfig build/linux/.config
	$(MAKE) -C $(LINUX_DIR) ARCH=arm CROSS_COMPILE=$(KERNEL_CROSS) O=$(CURDIR)/build/linux olddefconfig
	$(MAKE) -C $(LINUX_DIR) ARCH=arm CROSS_COMPILE=$(KERNEL_CROSS) O=$(CURDIR)/build/linux -j$$(nproc) zImage

clean:
	rm -rf build

# back to a fresh clone: next make downloads again
distclean: clean
	rm -rf dl $(LINUX_DIR)

# Makefile - builds my init (PID 1) for the board: init.rs -> build/init
#
# build/init is a static ARM program: everything it needs is inside, because there's no libc on the board.
# It's not part of the zImage: it goes onto the root file system (ext4 partition on the card) as /sbin/init.
#
# make            build/init (the first make also downloads Rust's standard library for the board, with rustup)
# make clean      deletes build/
#
# Works on its own (make in init/) and is also called by ../Makefile (make init, on Linux also plain make).
# Needs: rustc + rustup. No ARM gcc, rustc brings its own linker (rust-lld)

# armv7 = Cortex-A7, musl = small libc that gets linked in statically, eabihf = floats in the FPU registers (hard float)
TARGET = armv7-unknown-linux-musleabihf

# --edition 2021            without it rustc uses 2015
# -O                        optimize
# -C strip=symbols          throw away the debug info (5 MB -> 0.3 MB)
# --target                  build for the board, not for this PC
# -C linker=rust-lld        the PC's own linker can't link ARM
RUSTC_FLAGS = --edition 2021 -O -C strip=symbols --target $(TARGET) -C linker=rust-lld

# the folder where Rust's standard library for the board is (or will be, if it's not installed yet)
TARGET_LIB := $(shell rustc --print target-libdir --target $(TARGET))

.PHONY: all clean
.DELETE_ON_ERROR:

all: build/init

clean:
	rm -rf build

build:
	mkdir -p $@

# only runs if the folder doesn't exist yet
$(TARGET_LIB):
	rustup target add $(TARGET)

build/init: init.rs | build $(TARGET_LIB)
	rustc $(RUSTC_FLAGS) $< -o $@

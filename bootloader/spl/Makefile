# Makefile - builds the SPL (stage 1): build/spl.elf -> build/spl.bin -> build/spl-boot.bin
#
# spl-boot.bin = spl.bin + eGON checksum + padding to 512 bytes, done by ../../tools/mkboot0 (also built here, for the host)
# Flash: sudo dd if=build/spl-boot.bin of=/dev/<sd-card> bs=1024 seek=8
# Works on its own (make in spl/) and is also called by ../Makefile, which builds both stages.
# Shared settings (CROSS, CFLAGS, ...) come from ../config.mk, only the include paths are added here.
# Drivers used by both stages (uart, timer, clock, io, gpio, t113_regs, smhc, sd) are in ../common/, compiled into build/common/.

include ../config.mk

CFLAGS += -Iinclude -I../common/include
OBJ_FILES = build/start.o build/common/uart.o build/common/timer.o build/common/clock.o build/main.o build/dram.o build/common/smhc.o build/common/sd.o
.PHONY: all clean
.DELETE_ON_ERROR:

all: build/spl-boot.bin | build

clean:
	rm -rf build

build build/common:
	mkdir -p $@

build/%.o: src/%.c | build
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/%.o: src/%.S | build
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/common/%.o: ../common/src/%.c | build/common
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/spl.elf: $(OBJ_FILES) src/linker.ld | build
	$(CROSS)gcc $(CFLAGS) -T src/linker.ld -Wl,--orphan-handling=warn  $(OBJ_FILES) -o $@
	
build/spl.bin: build/spl.elf | build
	$(CROSS)objcopy $(OBJCPY_FLAGS) $< $@

../../tools/mkboot0: ../../tools/mkboot0.c
	cc $(HOSTFLAGS) $< -o $@

build/spl-boot.bin: build/spl.bin ../../tools/mkboot0 | build
	../../tools/mkboot0 $< $@

-include $(OBJ_FILES:.o=.d)

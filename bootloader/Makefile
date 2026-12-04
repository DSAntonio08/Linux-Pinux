# Makefile - builds both stages with one "make": the SPL (stage 1, via spl/Makefile) and the bootloader (stage 2)
#
# Stage 2 output: build/bl.elf -> build/bl.bin -> build/bl-boot.bin (../tools/mkboot0: padding to 512, length, checksum)
# Flash: sudo dd if=build/bl-boot.bin of=/dev/<sd-card> bs=1024 seek=1024
# Drivers shared with the SPL (uart, timer, clock, io, gpio, t113_regs, smhc, sd) are in common/, compiled into build/common/.

include config.mk

CFLAGS += -Iinclude -Icommon/include
OBJ_FILES = build/start.o build/main.o
COMMON_OBJ_FILES = build/common/uart.o build/common/clock.o build/common/timer.o build/common/sd.o build/common/smhc.o

.PHONY: all clean spl
.DELETE_ON_ERROR:

all: spl build/bl-boot.bin

# always go into spl/, its own Makefile decides if something is out of date
spl:
	$(MAKE) -C spl

clean:
	rm -rf build
	$(MAKE) -C spl clean

build build/common:
	mkdir -p $@

build/%.o: src/%.c | build
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/%.o: src/%.S | build
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/common/%.o: common/src/%.c | build/common
	$(CROSS)gcc $(CFLAGS) -c $< -o $@

build/bl.elf: $(OBJ_FILES) $(COMMON_OBJ_FILES) src/linker.ld | build
	$(CROSS)gcc $(CFLAGS) -T src/linker.ld -Wl,--orphan-handling=warn $(OBJ_FILES) $(COMMON_OBJ_FILES) -o $@

build/bl.bin: build/bl.elf | build
	$(CROSS)objcopy $(OBJCPY_FLAGS) $< $@

../tools/mkboot0: ../tools/mkboot0.c
	cc $(HOSTFLAGS) $< -o $@

build/bl-boot.bin: build/bl.bin ../tools/mkboot0 | build
	../tools/mkboot0 $< $@

-include $(OBJ_FILES:.o=.d) $(COMMON_OBJ_FILES:.o=.d)

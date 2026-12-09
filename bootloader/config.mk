# config.mk - settings shared by both stages, included by bootloader/Makefile and bootloader/spl/Makefile
#
# Only variables here, no rules. Each Makefile adds its own include paths to CFLAGS (with +=).

CROSS = arm-none-eabi-
CFLAGS = -mcpu=cortex-a7 -marm -mfloat-abi=soft -ffreestanding -nostdlib -Os -Wall -Wextra -MMD -MP
OBJCPY_FLAGS = -O binary
HOSTFLAGS = -Wall -Wextra -g -fsanitize=address,undefined

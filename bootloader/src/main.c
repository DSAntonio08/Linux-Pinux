/*
 * main.c - main() of stage 2 (the bootloader), runs in DRAM at 0x47000000
 *
 * Runs on the board, freestanding (no libc!), started by start.S via main() after the SPL jumped to it
 *
 * What it does (docs/phase_h.md):
 *   1. prints "hello from DRAM!" and the address of main (a bit above 0x47000000, proves it runs where it was linked)
 *   2. blinks the LED on PG13 5 times, then goes on (the SPL never touches the LED, so blinking = stage 2 runs)
 *   3. load_dtb():    device tree from sector 3072 (1.5 MiB): check magic + size (big endian, swapped), read it to 0x47F00000
 *   4. load_zimage(): kernel from sector 4096 (2 MiB): check magic, size = end - start from its header, read it to 0x42000000
 *   5. CNTFRQ = 24 MHz (timer_set_freq), read back and checked: Linux reads it to know how fast its timer runs
 *   6. jumps to the zImage with r0 = 0, r1 = 0xFFFFFFFF (no machine number, use the DTB), r2 = DTB address
 *      (ARM Linux boot protocol: Documentation/arch/arm/booting.rst in the kernel source)
 *
 * Card sectors and load addresses come from the boot layout at the end of t113_regs.h
 * No uart_init / clock setup / sd_init here: UART1, clocks, DRAM and the SD card are already set up by the SPL,
 * stage 2 just uses them. The card is still in transfer state at 25 MHz, so sd_read_blocks() works right away
 * A failing step prints a fail line over UART1 and stops stage 2 (main returns 1, start.S hangs in b .)
 * Linux never returns: if the jump ever comes back, that's printed as an error too
 */

#include "gpio.h"
#include "sd.h"
#include "t113_regs.h"
#include "timer.h"
#include "uart.h"

static int load_dtb(uint32_t *buf);
static int load_zimage(uint32_t *buf);

int main(void) {
    uart_puts("hello from DRAM!\r\n");
    uart_puthex32((uint32_t)main);
    uart_puts("\r\n");

    // set output
    gpio_set_func(PORT_G, 13, 1);

    // blink 5 times, then go on: the SPL never touches the LED, so blinking = stage 2 runs (phase F works)
    for (uint32_t i = 0; i < 5; i++) {
        gpio_write(PORT_G, 13, 1); // PG13 high (3V3), LED on
        timer_udelay(100000);
        gpio_write(PORT_G, 13, 0); // PG13 low (0V), LED off
        timer_udelay(100000);
    }

    uint32_t buf[128];
    if (load_dtb(buf) != 0) {
        uart_puts("loading dtb failed: stopping\r\n");
        return 1;
    }

    if (load_zimage(buf) != 0) {
        uart_puts("loading kernel failed: stopping\r\n");
        return 1;
    }

    timer_set_freq(HOSC_HZ);

    if (timer_get_freq() != HOSC_HZ) {
        uart_puts("setting timer frequency failed: CNTFRQ reads 0x");
        uart_puthex32(timer_get_freq());
        uart_puts(", expected 0x");
        uart_puthex32(HOSC_HZ);
        uart_puts(": stopping\r\n");

        return 1;
    }

    uart_puts("starting Linux at 0x");
    uart_puthex32(ZIMAGE_LOAD_ADDR);
    uart_puts(" and dtb is at 0x");
    uart_puthex32(DTB_LOAD_ADDR);
    uart_puts("\r\n");

    typedef void (*kernel_entry)(uint32_t zero, uint32_t mach_type, uint32_t dtb_addr);
    kernel_entry entry = (kernel_entry)ZIMAGE_LOAD_ADDR;
    entry(0, 0xFFFFFFFF, DTB_LOAD_ADDR);

    // if you're ever here something went wrong and the kernel couldn't start
    uart_puts("HEY! Why are you back here?\r\nJust joking - starting Linux failed: kernel returned: stopping\r\n");

    return 1;
}

static int load_dtb(uint32_t *buf) {
    if (sd_read_blocks(CARD_DTB_SECTOR, 1, buf) != 0) {
        uart_puts("failed to load dtb: could not read sector 3072\r\n");
        return 1;
    }

    /* Check for Magic 'D00DFEED' - backwards bc of le*/
    if (buf[0] != 0xEDFE0DD0) {
        uart_puts("failed to load dtb: sector 3072, bytes 0-3 are not \"D00DFEED\"\r\n");
        return 1;
    }

    uint32_t size = __builtin_bswap32(buf[1]);
    if (size == 0 || size > DTB_MAX_SIZE) {
        uart_puts("failed to load dtb: length 0x");
        uart_puthex32(size);
        uart_puts(" not plausible\r\n");
        return 1;
    }

    // add 511 to round up b4 calculating
    uint32_t sector_count = (size + 511) / 512;

    // read the whole DTB into DRAM
    if (sd_read_blocks(CARD_DTB_SECTOR, sector_count, (uint32_t *)DTB_LOAD_ADDR) != 0) {
        uart_puts("failed to load dtb: could not read data into DRAM\r\n");
        return 1;
    }
    return 0;
}

static int load_zimage(uint32_t *buf) {
    if (sd_read_blocks(CARD_ZIMAGE_SECTOR, 1, buf)) {
        uart_puts("failed to load zImage: could not read sector 4096\r\n");
        return 1;
    }

    /* Check for Magic '0x016F2818' - is alr le*/
    if (buf[9] != 0x016F2818) {
        uart_puts("failed to load zImage: sector 4096, bytes 0x24-0x27 are not 0x016F2818\r\n");
        return 1;
    }

    // size of zImage
    uint32_t size = buf[11] - buf[10];
    // 30MiB is card-space for the Kernel (2MiB to 32MiB)
    if (size == 0 || size > ZIMAGE_MAX_SIZE) {
        uart_puts("failed to load zImage: length 0x");
        uart_puthex32(size);
        uart_puts(" not plausible\r\n");
        return 1;
    }

    uint32_t sector_count = (size + 511) / 512;
    // read whole zImage Kernel into DRAM
    if (sd_read_blocks(CARD_ZIMAGE_SECTOR, sector_count, (uint32_t *)ZIMAGE_LOAD_ADDR) != 0) {
        uart_puts("failed to load zImage: could not read kernel into DRAM\r\n");
        return 1;
    }

    return 0;
}

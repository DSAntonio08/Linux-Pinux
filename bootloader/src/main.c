/*
 * main.c - main() of stage 2 (the bootloader), runs in DRAM at 0x47000000
 *
 * Runs on the board, freestanding (no libc!), started by start.S via main() after the SPL jumped to it
 *
 * What it does (phase F skeleton, docs/phase_f.md step 1):
 *   1. prints "hello from DRAM!" over UART1
 *   2. prints the address of main, should be a bit above 0x47000000 (proves it runs where it was linked)
 *   3. PG13 -> output, then blinks the LED forever (100 ms on, 100 ms off)
 *
 * No uart_init / clock setup here: UART1, clocks and DRAM are already set up by the SPL, stage 2 just uses them
 * Later (phase H) this becomes the real bootloader: load DTB + zImage from the card and start Linux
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

    uint32_t buf[128];
    if (load_dtb(buf) != 0) {
        uart_puts("loading dtb failed: stopping\r\n");
        return 1;
    }

    if (load_zimage(buf) != 0) {
        uart_puts("loading kernel failed: stopping\r\n");
        return 1;
    }

    // set output
    gpio_set_func(PORT_G, 13, 1);

    while (1) {
        gpio_write(PORT_G, 13, 1); // PG13 high (3V3), LED on
        timer_udelay(100000);
        gpio_write(PORT_G, 13, 0); // PG13 low (0V), LED off
        timer_udelay(100000);
    }
    return 0;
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
    /*
     * TODO: load the Linux kernel (zImage) from the card into DRAM, same idea as load_dtb above
     *
     * 6. read all those sectors from sector 4096 into DRAM at 0x42000000
     *    why 0x42000000: 32 MiB above the start of DRAM, the zImage unpacks the real kernel to 0x40008000,
     *    so it must not sit right there (Linux's booting.rst recommends this, awboot uses it too)
     */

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
    // 30MiB is card-space for the Kenel (2MiB to 32MiB)
    if (size == 0 || size > ZIMAGE_MAX_SIZE) {
        uart_puts("failed to load zImage: length 0x");
        uart_puthex32(size);
        uart_puts(" not plausible\r\n");
        return 1;
    }

    uint32_t sector_count = (size + 511) / 512;
    // read whole zImage Kenel into DRAM 
    if (sd_read_blocks(CARD_ZIMAGE_SECTOR, sector_count, (uint32_t *)ZIMAGE_LOAD_ADDR) != 0) {
        uart_puts("failed to load zImage: could not read kernel into DRAM\r\n");
        return 1;
    }

    return 0;
}

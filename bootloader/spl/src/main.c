/*
 * main.c - Secondary Program Loader, main() of the SPL (runs in SRAM / Static RAM)
 *
 * Runs on the board, freestanding (no libc!), started by start.S via main()
 *
 * SPLs tasks:
 *   1. establish a Stack and Initialize C globals (start.S)
 *   2. setup essential clocks and pins
 *   3. enable Serial-Output for debugging
 *   4. initialize DRAM / Dynamic RAM
 *   5. read following 'actual' Bootloader into DRAM
 *   6. jump to actual Bootloader
 *
 * 5 is load_bootloader() (docs/phase_f.md step 3): read the header at sector 2048 (1 MiB), check magic "OLIVE.BL",
 *   length and load address, read the image to 0x47000000, check the checksum. sd_init() runs before it
 * 6 is main(): only after load_bootloader() returned 0, jump to 0x47000000 through a function pointer
 * Every step prints an OK or fail line over UART1, a failing step stops the SPL (main returns 1). The LED is stage 2's
 */

#include "clock.h"
#include "dram.h"
#include "io.h"
#include "sd.h"
#include "t113_regs.h"
#include "uart.h"

static void dump_clock_state(void);
static int load_bootloader(uint32_t *buf);

int main(void) {
    uint32_t buf[128]; // exactly one sector

    clock_init_uart();
    uart_init(); // everything UART except clock
    // dump_clock_state();

    if (dram_init() != 0) {
        uart_puts("DRAM init failed: stopping\r\n");
        return 1;
    }
    uart_puts("DRAM init OK\r\n");

    if (sd_init() != 0) {
        uart_puts("SD init failed: stopping\r\n");
        return 1;
    }
    uart_puts("SD init OK\r\n");

    if (load_bootloader(buf) != 0) {
        uart_puts("loading bootloader failed: stopping\r\n");
        return 1;
    }

    uart_puts("jumping to 0x47000000\r\n");

    // fptr to stage 2: entry points to BL_LOAD_ADDR (0x47000000), calling it runs stage 2
    void (*entry)(void) = (void (*)(void))BL_LOAD_ADDR;
    entry();

    // stage 2 never returns, if it does something went wrong
    uart_puts("starting bootloader failed: bootloader returned: stopping\r\n");
    return 1;
}

/*
read each clock register at startup and print it next to its manual reset value, so you can see what the BROM changed.
*/
static void dump_clock_state(void) {

    struct clock_reg {
        const char *name;
        uint32_t offset;
        uint32_t reset_value;
    };

    static const struct clock_reg clock_regs[] = {
        {"PLL_CPU_CTRL", CCU_PLL_CPU, 0x4A001000},
        {"PLL_DDR_CTRL", CCU_PLL_DDR, 0x48002301},
        {"PLL_PERI_CTRL", CCU_PLL_PERI, 0x48216300},
        {"CPU_AXI_CFG", CCU_CPU_AXI_CFG, 0x00000301},
        {"PSI_CLK", CCU_PSI_CLK, 0x00000000},
        {"APB0_CLK", CCU_APB0_CLK, 0x00000000},
        {"APB1_CLK", CCU_APB1_CLK, 0x00000000},
    };

    for (uint32_t i = 0; i < sizeof(clock_regs) / sizeof(clock_regs[0]); i++) {
        uint32_t val = io_read32(CCU_BASE + clock_regs[i].offset);
        if (val != clock_regs[i].reset_value) {
            uart_puts(clock_regs[i].name);
            uart_puts(": ");
            uart_puthex32(val);
            uart_puts(" (reset ");
            uart_puthex32(clock_regs[i].reset_value);
            uart_puts(")");
            if (val != clock_regs[i].reset_value)
                uart_puts(" CHANGED");
            uart_puts("\r\n");
        }
    }
}

/*
 * Loads stage 2 (the bootloader) from the SD card into DRAM and checks it (docs/phase_f.md step 3)
 * stage 2 sits at 1 MiB = sector 2048: check its header (magic, length, load address), read it to 0x47000000,
 * check the checksum. buf: one sector of scratch space for the header
 * returns 0 if stage 2 is loaded and every check passed, 1 if a read or check fails. The jump is main's job
 */
static int load_bootloader(uint32_t *buf) {

    if (sd_read_blocks(CARD_BL_SECTOR, 1, buf) != 0) {
        uart_puts("loading bootloader failed: could not read sector 2048\r\n");
        return 1;
    }
    /* Check for magic 'OLIVE.BL' - backwards bc of le */
    if (buf[1] != 0x56494C4F || buf[2] != 0x4C422E45) {
        uart_puts("loading bootloader failed: sector 2048, bytes 4-11 are not \"OLIVE.BL\"\r\n");
        return 1;
    }

    if (buf[4] < 32 || buf[4] % 512 != 0 || buf[4] > BL_MAX_SIZE) {
        uart_puts("loading bootloader failed: length 0x");
        uart_puthex32(buf[4]);
        uart_puts(" not plausible\r\n");
        return 1;
    }

    if (buf[5] != BL_LOAD_ADDR) {
        uart_puts("loading bootloader failed: linked for 0x");
        uart_puthex32(buf[5]);
        uart_puts(", expected 0x47000000\r\n");
        return 1;
    }

    uint32_t *bl = (uint32_t *)BL_LOAD_ADDR;

    // read from sector 2048 on  the SD, sector_count = bytes/sector_size, where to - DRAM
    if (sd_read_blocks(CARD_BL_SECTOR, buf[4] / 512, bl) != 0) {
        uart_puts("loading bootloader failed: could not read the image into DRAM\r\n");
        return 1;
    }

    // Checksum - same as mkboot0: stamp in the checksum field, add up EVERY word of the image
    uint32_t expected = bl[3];
    // placeholder: mkboot0 added up the image with this value in bl[3], not with the result it wrote there later
    // so put it here also, otherwise the check would fail even tho nothing would be broken
    bl[3] = 0x5F0A6C39;

    uint32_t sum = 0;
    for (uint32_t i = 0; i < buf[4] / 4; i++) {
        sum += bl[i];
    }

    if (sum != expected) {
        uart_puts("loading bootloader failed: checksum 0x");
        uart_puthex32(sum);
        uart_puts(", expected 0x");
        uart_puthex32(expected);
        uart_puts("\r\n");
        return 1;
    }

    uart_puts("bootloader loaded, checksum OK\r\n");
    return 0;
}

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
#include "timer.h"
#include "uart.h"

int main(void) {
    uart_puts("hello from DRAM!\r\n");
    uart_puthex32((uint32_t)main);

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

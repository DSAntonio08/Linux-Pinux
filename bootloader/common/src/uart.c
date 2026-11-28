/*
 * uart.c - UART1 serial output driver, used for all debug messages of both stages (the SPL sets it up, stage 2 just uses it)
 *
 * Runs on the board, freestanding (no libc!), called from main.c and the other drivers
 *
 * Hardware: UART1 on PG6 (TX) / PG7 (RX), 3.3V levels (VCC-PG = 3V3)
 * Setting:  115200 baud, 8N1, polling (no interrupts)
 *
 * uart_init():
 *   1. clocks: clock_init_uart() in clock.c (APB1 -> 24 MHz, UART1 clock gate + reset)
 *   2. PG6/PG7 -> function 2 (UART1)
 *   3. UART setup: interrupts off, FIFO on, divisor 13 (24 MHz / 16 / 13 = 115385 baud, +0.16%), 8N1
 * uart_putc():     waits until the TX FIFO has space, then writes one char
 * uart_puts():     sends a string char by char
 * uart_puthex32(): sends a 32-bit value as 8 hex digits
 *
 * Works on the board (2026-11-25): whole SPL output read with a logic analyzer, no wrong characters
 *
 * Terminal: screen /dev/tty.usbserial-XXXX 115200
 * Logic analyzer (CH1 = PG6, GND = GND, CLK not needed), receive only:
 *   sigrok-cli -d fx2lafw --config samplerate=1m --time 10s -C D0 -P uart:tx=D0:baudrate=115200:format=ascii -A uart=tx-data
 *   start it first, then reset the board
 */

#include "uart.h"
#include "clock.h"
#include "gpio.h"
#include "io.h"
#include <stdint.h>

void uart_init(void) {
    // APB1 to 24MHz + UART1 clock gate open + out of reset, all in clock.c
    clock_init_uart();

    gpio_set_func(PORT_G, 6, 2); // UART1_TX
    gpio_set_func(PORT_G, 7, 2); // UART1_RX

    // Configure:
    // - UART1 Baudrate too 115200
    // - UART Config 8N1 (8data, 1stop, no parity)
    // - FIFO

    uintptr_t addr = UART1_BASE;
    io_write32(addr + 0x04, 0x0);  // disable Interrupt by writing 0 in 0x02500404; because we send via polling, not Interrupt
    io_write32(addr + 0x08, 0xf7); // enable FIFO Puffer for MSGs

    // LCR (Line Control Register, addr + 0x0c) = the register where the UART settings are made
    // DLAB = a switch, that selects the 'function' of 2 addresses (0x00 & 0x04); depending on state they do something different
    io_setbits_le32(addr + 0x0c, 1u << 7);       // DLAB to 1: enable 'Baud-Rate division Register' to select Baud Rate
    io_write32(addr + 0x00, 0xd & 0xff);        // write first half od 'Baud-Rate divisor'
    io_write32(addr + 0x04, (0xd >> 8) & 0xff); // write second half od 'Baud-Rate divisor'
    io_clearbits_le32(addr + 0x0c, 1u << 7);     // DLAB to 0

    // clear the 5 last bits (0x1f = 00011111), then set the UART frame format to 8 data bits, 1 stop bit, no parity (8N1)
    // I set exactly those bits, bc theyre 'defined' that way in the T113's User Manual
    io_clearsetbits_le32(addr + 0x0c, 0x1f, (0x3u << 0) | (0u << 2) | (0x0u << 3));
}

void uart_putc(char c) {
    // Put whatever you wanna send into the Send-Register if it's not occupied already

    uintptr_t addr = UART1_BASE;
    while ((io_read32(addr + 0x7c) & (0x1u << 1)) == 0)
        ;
    io_write32(addr + 0x00, c);
}

void uart_puts(const char *s) {
    while (*s != 0) {
        uart_putc(*s);
        s++;
    }
}

static uint32_t nibble(uint32_t val, uint32_t k) { return (val >> (4 * k)) & 0x0F; }

void uart_puthex32(uint32_t val) {
    const char *lookup = "0123456789ABCDEF";

    for (int i = 7; i >= 0; i--) {
        uint32_t n = nibble(val, i);
        uart_putc(lookup[n]);
    }
}

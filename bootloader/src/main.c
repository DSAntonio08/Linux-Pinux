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

/*
 * timer.h - ARM Generic Timer of the Cortex-A7, implemented in timer.c, used by both stages
 *
 *   timer_udelay()    busy-wait delay in microseconds (SPL: DRAM + SD init, clock setup; stage 2: LED blink)
 *   timer_set_freq()  writes CNTFRQ = the counter frequency in Hz, which Linux reads (stage 2, before starting Linux)
 *   timer_get_freq()  reads CNTFRQ back
 */

#pragma once

#include <stdint.h>

void timer_udelay(uint32_t us);
void timer_set_freq(uint32_t hz);
uint32_t timer_get_freq(void);

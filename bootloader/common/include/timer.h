/*
 * timer.h - busy-wait delay, used by both stages (SPL: DRAM + SD init, clock setup)
 */

#pragma once

#include <stdint.h>

void timer_udelay(uint32_t us);

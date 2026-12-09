/*
 * timer.c - microsecond delay and the counter frequency register, using the ARM Generic Timer of the Cortex-A7
 *
 * The Generic Timer has a 64-bit counter (CNTPCT) that counts up all the time, fed by the 24 MHz crystal
 * It is part of the CPU, not a T113 peripheral, so it is read over CP15 (like VBAR/SCTLR in start.S)
 * Counting needs no setup: 24 ticks = 1 us, so timer_udelay works right away
 *
 * timer_set_freq / timer_get_freq: write / read CNTFRQ, the register that tells software (Linux) how fast the counter runs.
 * The CPU doesn't know that by itself, and only secure mode may write it, so stage 2 sets it before starting Linux
 *
 * Why not a for-loop that counts: its speed depends on the CPU clock, which changes once clock.c raises PLL_CPU
 *
 * Only multiply, never divide: a 64-bit division needs libgcc (__aeabi_uldivmod), which -nostdlib doesn't link
 *
 */

#include "timer.h"
#include "t113_regs.h"

#define TICKS_PER_US (HOSC_HZ / 1000000u) // 24 MHz crystal -> 24 counter ticks per microsecond

/*
 * reads the current value of the counter = "what time is it", in ticks since power-on
 * CNTPCT = Counter-timer Physical Count register (ARM's name), the Generic Timer's 64-bit counter, +24 every us
 * only used by timer_udelay below: read it once at the start, then again until enough ticks passed
 */
static uint64_t read_cntpct(void) {
    uint32_t low, high;
    // mrrc --> move to 2 ARM Registers from Coprocessor; CNTPCT is 64 bit, so it comes in 2 halves
    __asm__ volatile("mrrc p15, 0, %0, %1, c14" : "=r"(low), "=r"(high));
    return ((uint64_t)high << 32) | low; // glue the 2 halves together
}

void timer_udelay(uint32_t us) {
    uint64_t start = read_cntpct();
    uint64_t ticks = (uint64_t)us * TICKS_PER_US; // cast first, so the multiplication can't overflow 32 bit

    // subtracting (instead of comparing to start + ticks) still works if the counter ever wraps around
    while (read_cntpct() - start < ticks)
        ;
}

/*
 * writes the counter frequency in Hz (ticks per second), for the T113: 24000000
 * CNTFRQ = Counter-timer Frequency register (ARM's name), same CP15 group (c14) as CNTPCT
 * it's only a number for software to read, the hardware doesn't use it: writing it does NOT change how fast CNTPCT counts
 * nobody sets it after reset, and only secure mode may write it (the bootloader runs in secure mode, Linux doesn't),
 * so stage 2 writes it before jumping to Linux. Linux reads it to know how fast its time passes
 */
void timer_set_freq(uint32_t hz) {
    // mcr --> move to Coprocessor from ARM Register; CNTFRQ is 32 bit, so 1 register is enough
    // "r"(hz) stands after the 2nd colon = input: the value goes INTO the asm (read_cntpct has outputs after the 1st)
    __asm__ volatile("mcr p15, 0, %0, c14, c0, 0" : : "r"(hz));
    // isb = Instruction Synchronization Barrier: CP15 writes don't have to take effect right away,
    // isb waits until they have, so a read right after (timer_get_freq) sees the new value
    __asm__ volatile("isb");
}

/*
 * reads the counter frequency back from CNTFRQ (what Linux will see), in Hz
 */
uint32_t timer_get_freq(void) {
    uint32_t hz;
    // mrc --> move to ARM Register from Coprocessor; same register as above, other direction
    __asm__ volatile("mrc p15, 0, %0, c14, c0, 0" : "=r"(hz));
    return hz;
}

/*
 * start.S - the first code of stage 2 (the bootloader), runs after the SPL jumps to it
 *
 * Runs at 0x47000000 (DRAM), loaded there by the SPL from the card (sector 2048, 1 MiB)
 *
 * What it does:
 *   1. header (32 bytes), so the SPL can check the image before jumping:
 *        0x00  branch to bl_entry (skips the header)
 *        0x04  magic "OLIVE.BL"
 *        0x0C  checksum (placeholder, the header tool writes the real value)
 *        0x10  image size (bootl_size, from the linker)
 *        0x14  load address (address of start = 0x47000000, from the linker)
 *        0x18  reserved, 0
 *   2. sp = stack_top (from the linker)
 *   3. clear .bss (zero it word by word, bss_start..bss_end from the linker), DRAM is random after power-on
 *   4. bl main, and b . if main ever returns
 *
 * No CPU setup here (mode, IRQ/FIQ, MMU, caches, VBAR, SMP bit): the SPL's start.S already did it
 * and a jump doesn't change it. Exceptions still go to the SPL's vector table in SRAM (b . there)
 *
 * Built with arm-none-eabi-gcc -c like the SPL's start.S (needed as soon as a #define gets added here)
 */

.syntax unified
@ CPU used by the T113-S3
.cpu cortex-a7
@ Generate ARM Instructions
.arm

.section .text.entry, "ax"

.global start
.type start, %function

start:
    b bl_entry
    .byte 'O','L','I','V','E','.','B','L'
    .long 0x12345678 
    /* image size */
    .long bootl_size
    .long start /* translates to 0x47000000 */
    /* reserve a doubleword */
    .long 0x0 
    .long 0x0 

bl_entry: 
    /* set the stack-pointer */
    ldr sp, =stack_top

    ldr r0, =bss_start
    ldr r1, =bss_end
    mov r2, #0

bss_loop: 
    /* r0 == r1 */
    cmp r0,r1 
    bhs bss_done
    /* write 0 to the address in r0, then add 4 to r0 */
    str r2, [r0], #4
    b bss_loop

bss_done:
    bl main
    b .

.size start, . - start

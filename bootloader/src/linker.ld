/*
 * linker.ld - tells the linker WHERE everything of stage 2 (the bootloader) goes in DRAM (0x47000000, 1M)
 *
 * The SPL loads the whole image (header included) from the card to 0x47000000 and jumps to byte 0.
 * So the link address must be the load address, and .data is already in place (no copy loop needed).
 *
 * Memory layout:
 *   0x47000000  .text.entry  header + start.S (must be first, the SPL jumps to byte 0)
 *               .text        C code
 *               .rodata      const + strings
 *               .data        globals with a value
 *               ------------ bootl_end, everything above here is in the .bin
 *               .bss         globals that start at 0 (NOLOAD, start.S zeroes it, DRAM is random after power-on)
 *               free
 *   0x470FC000  .stack       16K, grows down (NOLOAD)
 *   0x47100000  stack_top
 *
 * Symbols for start.S: bootl_start, bootl_size, bss_start, bss_end, stack_top
 * ASSERTs stop the build if .bss isn't 4-byte aligned or runs into the stack, or if the image (bootl_size)
 * is bigger than the 512K reserved for it on the card (sector 2048 up to the DTB at 1.5 MiB)
 *
 */

/* DRAM address space starts at 0x40000000: manual 3.1 Memory Mapping, p.34 (same table as SRAM A1 for the SPL).
 * 0x47000000, 1M and 16K are not from the manual, they're my choice: 0x47000000 from docs/bootloader_plan.md section 4,
 * 1M and 16K from docs/phase_f.md section 3 */
START_ADDRESS = 0x47000000;
/* K = times 1024 (1K = 1024 bytes), M = times 1024 * 1024 (1M = 1048576 bytes) */
SIZE_BYTES = 1M; /* size of the memory area the linker may fill with stage 2 (code, data, .bss, stack). Only a small piece of the 128 MB DRAM */
STACK_SIZE = 16K; 

ENTRY(start)

/* Define avail. Memory */
MEMORY 
{
    /* rwx = read,write,executable */
    DRAM (rwx) : ORIGIN = START_ADDRESS, LENGTH = SIZE_BYTES
}

SECTIONS
{
    .text : {
        /* Record the address before the boot header */
        bootl_start = .; /* 0x47000000 */
        /* Place the entry code and header here
        basically the asm and the linker talk to 1 another over this "input asm here" call */
        KEEP(*(.text.entry))
        *(.text*)
    } > DRAM

    .rodata : { 
        *(.rodata*) 
    } > DRAM
    .data : {  
        *(.data*) 
    } > DRAM

    /* Record the address just after these contents */
    bootl_end = .;
    
    .bss (NOLOAD) : {
        /* round up to the next multiple of 4 */ 
        . = ALIGN(4); /* We do this, because the clear loop in start.S writes 4 bytes per step */
        bss_start = .;
        *(.bss*) /* from every file, put every .bss type var here */
        *(COMMON) 
        . = ALIGN(4);
        bss_end = .;
    } > DRAM    

    /* that the STACK starts at this Address */
    .stack ORIGIN(DRAM) + LENGTH(DRAM) - STACK_SIZE (NOLOAD) : {
        stack_bottom = .;
        . = . + STACK_SIZE;
        stack_top = .;
    } > DRAM

    /* Calculate the image length in bytes */
    bootl_size = bootl_end - bootl_start;

    /* if ! - give error msg "bss not aligned" */
    ASSERT(bss_start % 4 == 0 && bss_end % 4 == 0, "bss not 4-byte aligned")
    ASSERT(bss_end <= stack_bottom, "bss overlaps stack") 
    ASSERT(bootl_size <= 512k, "bootloader bigger than 512K, doesn't fit the card area at 1 MiB")
}

/*
 * t113_regs.h - all T113-S3 register addresses and clock facts I use, in ONE place
 *
 * Every address is defined in exactly one header, so if one is wrong I only fix it once
 * DRAM controller registers live in dram_regs.h (only dram.c needs them) 
 * Source: Allwinner T113-S3 User Manual
 * Exception: the boot layout at the end (card sectors, load addresses) is my own choice, not from the manual
 */

#pragma once

/* Source: Allwinner T113-S3 User Manual */

/* ---- CCU (Clock Controller Unit) ---- */
#define HOSC_HZ 24000000u /* 24 MHz crystal (HOSC), every clock and the Generic Timer start from it */
#define CCU_BASE 0x02001000u
#define CCU_UART_BGR 0x90Cu /* UART bus gate + reset, p.118-119 */
#define CCU_PLL_CPU 0x0000  /* p. 67-68 */
#define CCU_PLL_DDR 0x0010
#define CCU_PLL_PERI 0x0020
#define CCU_CPU_AXI_CFG 0x0500
#define CCU_PSI_CLK 0x0510
#define CCU_APB0_CLK 0x0520
#define CCU_APB1_CLK 0x524u /* APB1 clock source/dividers */

#define CCU_DRAM_CLK 0x800u  /* DRAM clock source/divider + gate, p.xx */
#define CCU_DRAM_BGR 0x80Cu  /* DRAM bus gate + reset */
#define CCU_MBUS_CLK 0x540u  /* MBUS clock + reset */

#define CCU_SMHC0_CLK 0x830u /* SMHC0 clock: gate (bit 31), source (bits 26:24), N (bits 9:8), M (bits 3:0), around p.114 */
#define CCU_SMHC_BGR 0x84Cu  /* SMHC0-2 bus gate (bits 0-2) + reset (bits 16-18), around p.117 */

/* bits that are the same in every PLL_*_CTRL_REG, p.70 */
#define PLL_EN (1u << 31)          /* main switch */
#define PLL_LDO_EN (1u << 30)      /* PLL power supply, default 1 */
#define PLL_LOCK_EN (1u << 29)     /* start lock detection */
#define PLL_LOCK (1u << 28)        /* read-only, 1 = output is stable */
#define PLL_OUTPUT_GATE (1u << 27) /* 1 = clock goes out to the chip */

/* ---- GPIO ---- */
#define GPIO_BASE 0x02000000u
#define GPIO_PG_CFG0 0x120u /* PG0..PG7, 4 bits per pin */
#define GPIO_PG_CFG1 0x124u /* PG8..PG15, 4 bits per pin */
#define GPIO_PG_DAT 0x130u  /* PG data, 1 bit per pin */

/* ---- UART ---- */
#define UART1_BASE 0x02500400u

/* ---- SMHC (SD/MMC Host Controller) ---- */
#define SMHC0_BASE 0x04020000u /* SMHC0 = microSD card slot, manual 7.2 */

/* ---- Memory map (manual 3.1 Memory Mapping, p.34) ---- */
#define DRAM_START 0x40000000u /* start of the DRAM address range */

/* ---- Boot layout: my choice, NOT from the manual (docs/bootloader_plan.md section 4, docs/phase_h.md section 1) ---- */
/* exception: CARD_SPL_SECTOR and SPL_MAX_SIZE are fixed by the chip (Boot ROM + 32 KiB SRAM A1) */
/* where each part sits on the card, in 512-byte sectors (no partition table, written with dd) */
#define CARD_SPL_SECTOR 16u      /* 8 KiB: stage 1 (spl-boot.bin, fixed by Boot ROM) */
#define CARD_BL_SECTOR 2048u     /* 1 MiB: stage 2 (bl-boot.bin) */
#define CARD_DTB_SECTOR 3072u    /* 1.5 MiB: olivepi.dtb */
#define CARD_ZIMAGE_SECTOR 4096u /* 2 MiB: zImage */

/* how big each part may be = its space on the card, up to the next part */
#define SPL_MAX_SIZE (32u * 1024u)            /* 8 -> 40 KiB (SRAM A1, fixed by chip) */
#define BL_MAX_SIZE (512u * 1024u)            /* 1 -> 1.5 MiB */
#define DTB_MAX_SIZE (512u * 1024u)           /* 1.5 -> 2 MiB */
#define ZIMAGE_MAX_SIZE (30u * 1024u * 1024u) /* 2 -> 32 MiB */

/* where each part goes in DRAM */
#define BL_LOAD_ADDR 0x47000000u     /* DRAM + 112 MiB, must match START_ADDRESS in src/linker.ld */
#define DTB_LOAD_ADDR 0x47F00000u    /* last MiB of DRAM, far away from what the kernel touches early */
#define ZIMAGE_LOAD_ADDR 0x42000000u /* DRAM + 32 MiB, the kernel unpacks itself to 0x40008000 (booting.rst) */

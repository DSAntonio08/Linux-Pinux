# Linux Pinux

A lightweight Linux distribution for my own hardware.

This is my final-year electrical engineering high school project (Matura project). I designed the OlivePi board around the Allwinner T113-S3 with 128 MB of integrated RAM. Now I’m working on the software that will run on it.

I want to understand what happens from the moment the board gets power to the point where I can use it. My goal is to write my own **Linux**  Distro.

There is no fixed application for the finished system. I’m building it to learn about embedded systems, Linux and computer engineering.

## Hardware

The OlivePi board includes:

- Allwinner T113-S3 with 128 MB RAM
- microSD as the main boot medium
- SPI-NOR flash
- UART for debugging
- Four USB-A ports through a USB hub
- Ethernet
- HDMI through an ADV7511
- USB-C for power

## Current state

The hardware is up and running, and the full boot chain from power-on to my own init program and a shell now works on the board.

The OlivePi PCB has arrived and is assembled. I measured every supply voltage and they are all correct.

My own SPL (Secondary Program Loader, the first code that runs after the chip's Boot ROM) runs on the board:

- The Boot ROM loads my image from microSD (eGON.BT0 header from `start.S`, checksum and padding from `tools/mkboot0`).
- A UART1 driver (PG6/PG7, 115200 8N1). Tested on the board on 24 November 2026 ("Hello World" decoded on the oscilloscope). On 25 November 2026 I read the whole SPL output with a logic analyzer and `sigrok-cli`.
- A small GPIO driver for ports B–G (`gpio_set_func`, `gpio_read`, `gpio_write`, pull-ups/downs) blinks an LED on PG13.
- The DRAM init (ported from awboot) finishes without errors and passes its write/read test.
- My own microSD driver (`smhc.c` for the controller, `sd.c` for the card) reads sectors from the card. Tested at 400 kHz by reading back the SPL's own `eGON.BT0` header from sector 16. After the card setup it switches to 25 MHz, tested on the board on 24 November 2026 (same sector 16 check: "Hello World" over UART only prints after it passed). Reading several sectors in one call (`sd_read_blocks` with count > 1) works too: on 24 November 2026 it read 1024 sectors (512 KiB) of a test pattern in one call, every word correct.

From there, the rest of the boot chain into Linux works on the board as well (tested on 23 December 2026):

- My own second stage (the bootloader), which the SPL loads from the card into DRAM, checks (magic, length, load address, checksum) and starts.
- The bootloader loads the device tree and the Linux kernel from the card, sets the timer frequency register (CNTFRQ) and starts Linux.
- A Linux 6.18.66 kernel, built from the mainline source with my own configuration (`kernel/olivepi_defconfig`), and a device tree for the board (`kernel/olivepi.dts`). Since 28 December 2026 it mounts its root file system, an ext4 partition on the microSD card.
- My own flashing tool in Rust (`tools/mkcard.rs`, standard library only), run via `make flash` to write all four images onto the microSD card. On Linux it also copies init and busybox onto the ext4 partition.

On top of that runs the start of my own user space:

- My own init program in Rust (`init/init.rs`, PID 1). It mounts `/proc`, `/sys` and `/tmp`, starts a shell, starts a new one when it ends, collects dead processes, sets the hostname and shuts down cleanly (`poweroff` and `reboot`: end all programs, save everything, make the root file system read-only). Tested on the board on 1 January 2027.
- busybox as the shell and for the basic commands (`busybox/`, one static ARM program). So far it only ran test commands that init gave it, because my UART plug is missing. Typing into the shell isn't tested yet.
- Ethernet is described in the device tree and its drivers are in the kernel, but it doesn't work yet: the PHY chip (LAN8720A) on my board doesn't start its internal 1.2 V supply, most likely a bad solder joint or a dead chip.

## Code map

![Code map: build on the PC, Boot ROM, SPL, bootloader (stage 2), Linux and my init](docs/code_map.excalidraw.svg)

Source: [`docs/code_map.mmd`](docs/code_map.mmd) (Mermaid, imported into Excalidraw), state 2027-01-01.

## Building

Everything is built from the top folder:

```
make            # both boot stages + the device tree (and on Linux: init + zImage)
make clean
make flash      # builds first (on Linux also busybox), then writes everything to the microSD card
```

`make flash` runs `tools/mkcard` (Rust, `tools/mkcard.rs`). It reads the card layout from `t113_regs.h`, checks that all four images fit their slots, lists only external disks, asks which one is the card, shows it and asks again before writing. Then it unmounts the card, writes every image at its sector (padded to 512 bytes) and syncs.

On Linux it then looks for the ext4 partition with the label `olivepi`, copies init to `/sbin/init` and busybox to `/bin/busybox` and makes the links (`/bin/sh`, `/bin/ls`, ...). It never creates or formats a partition, so that has to be done by hand once:

- partition table: MBR, never GPT (GPT would overwrite the SPL)
- partition 1 starts at sector 65536 (32 MiB), behind the four images
- `mkfs.ext4 -L olivepi /dev/<partition>`

The boot stages are built with the Arm GNU toolchain (`arm-none-eabi-gcc`). `make` in `bootloader/` alone works too. It produces `spl/build/spl-boot.bin` (stage 1, the SPL) and `build/bl-boot.bin` (stage 2, the bootloader). `tools/mkboot0` pads both to whole 512-byte sectors and adds length and checksum. The Boot ROM reads the SPL from the microSD card at an offset of 8 KiB, and the SPL loads the bootloader from 1 MiB:

```
sudo dd if=spl/build/spl-boot.bin of=/dev/<sd-card> bs=1024 seek=8
sudo dd if=build/bl-boot.bin of=/dev/<sd-card> bs=1024 seek=1024
```

Code shared by both stages (UART, clocks, timer, GPIO, the SD card driver) lives in `bootloader/common/`.

The device tree is built in `kernel/` (needs `dtc`). The first `make` downloads the Linux source from kernel.org and checks its checksum:

```
cd kernel
make
sudo dd if=build/olivepi.dtb of=/dev/<sd-card> bs=1024 seek=1536
```

The kernel itself (`make zimage`, Linux only) is built with a Linux ARM toolchain from the same source and `kernel/olivepi_defconfig`, and GitHub Actions builds all four images automatically on releases. On macOS, `zImage` is copied or downloaded to `kernel/zImage` (not in git) and goes to 2 MiB on the card (`seek=2048`).

Init is built with `make init` (needs `rustc` and `rustup`), busybox with `make busy` (Linux only, needs an ARM Linux gcc with a static libc). Both are static programs, because there is no libc on the board.

## Planned development

- [x] Get the first UART output from my own code.
- [x] Drive GPIOs (blinking LED on PG13).
- [x] Check that the timer really runs at 24 MHz.
- [x] Set up clocks and PLLs.
- [x] Initialize DRAM.
- [x] Load the next bootloader stage from microSD.
- [x] Develop the bootloader until it can start Linux.
- [x] Mount a root file system and start my own init program.
- [x] Start a shell from init, restart it and collect dead processes.
- [x] Set the hostname and shut down cleanly (`poweroff`, `reboot`).
- [ ] Finish the minimal user space: typing into the shell, network.
- [ ] Bring up USB, Ethernet and HDMI step by step.

I’ll document what works, what doesn’t and what I learn along the way.

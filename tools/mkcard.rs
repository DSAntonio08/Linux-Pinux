/*
 * mkcard - writes all 4 boot images onto the uSD card, so I don't have to type 4 "sudo dd" lines by hand
 *
 * Runs on the PC (Mac / Linux), NOT on the board. Only the standard library, so rustc alone builds it (no cargo)
 *
 * What it does:
 *   1. read the card layout from bootloader/common/include/t113_regs.h (CARD_*_SECTOR, *_MAX_SIZE), so it's only in one place
 *   2. read the 4 images and check each one fits before the next one starts:
 *        bootloader/spl/build/spl-boot.bin   SPL (stage 1)
 *        bootloader/build/bl-boot.bin        bootloader (stage 2)
 *        kernel/build/olivepi.dtb            device tree
 *        kernel/zImage                       Linux, built on the Linux PC and copied over (docs/bring_kernel.md)
 *   3. list only external disks (Mac: diskutil list external physical, Linux: lsblk, only usb/mmc) and ask which one
 *   4. show its name + size, ask "are you sure? (y/n)", anything but y stops
 *   5. unmount it (Mac: diskutil unmountDisk, Linux: umount every partition)
 *   6. write each image at sector * 512, padded with 0s to a multiple of 512 (a raw disk only takes whole sectors).
 *      Mac: /dev/rdiskN instead of /dev/diskN (raw, much faster)
 *   7. sync, so everything is really on the card before I pull it out
 *
 * The card has no partition table, the images sit at fixed sectors. Whatever was there before gets overwritten
 *
 * Usage: make flash (builds everything first), or sudo tools/mkcard from the repo root (the paths above are relative to it)
 *
 */

use std::fs;
use std::io;
use std::path;

#[derive(Debug)]
struct card_layout {
    spl_sector: u64,
    bl_sector: u64,
    dtb_sector: u64,
    zimage_sector: u64,
    spl_max_size: u64,
    bl_max_size: u64,
    dtb_max_size: u64,
    zimage_max_size: u64,
}

#[derive(Debug)]
struct boot_image {
    spl: Vec<u8>,
    stage_2: Vec<u8>,
    dtb: Vec<u8>,
    z_image: Vec<u8>,
}

fn main() {}

fn read_lines(filename: &str) -> Vec<String> {
    fs::read_to_string(filename)
        .expect("Failed to read file.")
        .lines() // split the string into an iterator of string slices
        .map(String::from) // make each slice into a string
        .collect() // gather them together into a vector
}

fn parse_str_to_int(string_val: &str) -> u64 {
    string_val
        .trim_matches(|c| c == '(' || c == ')')
        .split('*')
        .map(|part| part.trim().trim_end_matches('u').parse::<u64>().unwrap())
        .product()
}

fn get_card_layout() -> card_layout {
    const REGS_PATH: &str = "bootloader/common/include/t113_regs.h";
    let mut layout = card_layout {
        spl_sector: 0,
        bl_sector: 0,
        dtb_sector: 0,
        zimage_sector: 0,
        spl_max_size: 0,
        bl_max_size: 0,
        dtb_max_size: 0,
        zimage_max_size: 0,
    };

    for line in read_lines(REGS_PATH) {
        let code = line.split("/*").next().unwrap_or("");
        let mut words = code.split_whitespace();
        let Some("#define") = words.next() else {
            continue;
        };
        let Some(name) = words.next() else {
            continue;
        };
        match name {
            "CARD_SPL_SECTOR" => layout.spl_sector = parse_str_to_int(&words.collect::<String>()),
            "CARD_BL_SECTOR" => layout.bl_sector = parse_str_to_int(&words.collect::<String>()),
            "CARD_DTB_SECTOR" => layout.dtb_sector = parse_str_to_int(&words.collect::<String>()),
            "CARD_ZIMAGE_SECTOR" => {
                layout.zimage_sector = parse_str_to_int(&words.collect::<String>())
            }
            "SPL_MAX_SIZE" => layout.spl_max_size = parse_str_to_int(&words.collect::<String>()),
            "BL_MAX_SIZE" => layout.bl_max_size = parse_str_to_int(&words.collect::<String>()),
            "DTB_MAX_SIZE" => layout.dtb_max_size = parse_str_to_int(&words.collect::<String>()),
            "ZIMAGE_MAX_SIZE" => {
                layout.zimage_max_size = parse_str_to_int(&words.collect::<String>())
            }
            _ => continue,
        }
    }
    let fields = [
        layout.spl_sector,
        layout.bl_sector,
        layout.dtb_sector,
        layout.zimage_sector,
        layout.spl_max_size,
        layout.bl_max_size,
        layout.dtb_max_size,
        layout.zimage_max_size,
    ];
    assert!(!fields.contains(&0), "Missing layout define in {REGS_PATH}");
    layout
}

fn ensure_non_empty_file(path: &path::Path) -> io::Result<()> {
    let meta = fs::metadata(path)?;

    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a regular file", path.display()),
        ));
    }

    if meta.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is 0 bytes", path.display()),
        ));
    }

    Ok(())
}

fn ensure_fits_limit(name: &str, actual_bytes: usize, max_bytes: u64) -> io::Result<()> {
    let fits = match u64::try_from(actual_bytes) {
        Ok(len) => len <= max_bytes,
        Err(_) => false,
    };
    if !fits {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{name} is too big ({actual_bytes} bytes, max {max_bytes} bytes)"),
        ));
    }
    Ok(())
}

fn read_check_imgs(layout: &card_layout) -> std::io::Result<boot_image> {
    const SPL_BOOT: &str = "bootloader/spl/build/spl-boot.bin";
    const BL_STAGE_2: &str = "bootloader/build/bl-boot.bin";
    const DEVICE_TREE: &str = "kernel/build/olivepi.dtb";
    const KERNEL_BUILT: &str = "kernel/build/linux/arch/arm/boot/zImage";
    const KERNEL_DOWNLOADED: &str = "kernel/zImage";

    let kernel_path = if path::Path::new(KERNEL_BUILT).exists() {
        KERNEL_BUILT
    } else if path::Path::new(KERNEL_DOWNLOADED).exists() {
        KERNEL_DOWNLOADED
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no zImage found at {KERNEL_BUILT} or {KERNEL_DOWNLOADED}"),
        ));
    };

    ensure_non_empty_file(path::Path::new(SPL_BOOT))?;
    ensure_non_empty_file(path::Path::new(BL_STAGE_2))?;
    ensure_non_empty_file(path::Path::new(DEVICE_TREE))?;
    ensure_non_empty_file(path::Path::new(kernel_path))?;

    let image = boot_image {
        spl: fs::read(SPL_BOOT)?,
        stage_2: fs::read(BL_STAGE_2)?,
        dtb: fs::read(DEVICE_TREE)?,
        z_image: fs::read(kernel_path)?,
    };

    ensure_fits_limit("SPL", image.spl.len(), layout.spl_max_size)?;
    ensure_fits_limit("bootloader (stage 2)", image.stage_2.len(), layout.bl_max_size)?;
    ensure_fits_limit("DTB", image.dtb.len(), layout.dtb_max_size)?;
    ensure_fits_limit("zImage", image.z_image.len(), layout.zimage_max_size)?;

    Ok(image)
}

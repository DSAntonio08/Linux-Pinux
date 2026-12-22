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
 *   4. show its name + size, ask "are you sure? (y/n)": y goes on, n stops, anything else asks again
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
use std::io::Write;
use std::io::{Seek, SeekFrom};
use std::path;

#[derive(Debug)]
struct CardLayout {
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
struct BootImage {
    spl: Vec<u8>,
    stage_2: Vec<u8>,
    dtb: Vec<u8>,
    z_image: Vec<u8>,
}

#[derive(Copy, Clone)]
enum Os {
    MacOs,
    Linux,
}

#[derive(Debug)]
struct Disk {
    dev: String,
    size: String,
    name: String,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("mkcard: {e}"); // eprintln! = println! to stderr (the error output)
        std::process::exit(1); // exit code 1, so make knows it failed
    }
}

fn run() -> io::Result<()> {
    let layout = get_card_layout();
    let image = read_check_imgs(&layout)?;
    let os = current_os();
    let disks = list_external_disks(os)?;
    let disk = select_disk(disks)?;
    confirm_disk_selection(&disk)?;
    umount_disk(os, &disk)?;
    write_imgs(os, &disk, &layout, &image)?;
    println!("Done, you can pull out the card");

    Ok(())
}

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

fn get_card_layout() -> CardLayout {
    const REGS_PATH: &str = "bootloader/common/include/t113_regs.h";
    let mut layout = CardLayout {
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
            "CARD_ZIMAGE_SECTOR" => layout.zimage_sector = parse_str_to_int(&words.collect::<String>()),
            "SPL_MAX_SIZE" => layout.spl_max_size = parse_str_to_int(&words.collect::<String>()),
            "BL_MAX_SIZE" => layout.bl_max_size = parse_str_to_int(&words.collect::<String>()),
            "DTB_MAX_SIZE" => layout.dtb_max_size = parse_str_to_int(&words.collect::<String>()),
            "ZIMAGE_MAX_SIZE" => layout.zimage_max_size = parse_str_to_int(&words.collect::<String>()),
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
    // ? is the shorthand for:
    // match expr {
    // Ok(val) => val,
    // Err(err) => return Err...
    // }
    let meta = fs::metadata(path)?;

    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{} is not a regular file", path.display())));
    }

    if meta.len() == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{} is 0 bytes", path.display())));
    }

    Ok(())
}

fn ensure_fits_limit(name: &str, actual_bytes: usize, max_bytes: u64) -> io::Result<()> {
    let fits = match u64::try_from(actual_bytes) {
        Ok(len) => len <= max_bytes,
        Err(_) => false,
    };
    if !fits {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{name} is too big ({actual_bytes} bytes, max {max_bytes} bytes)")));
    }
    Ok(())
}

fn read_check_imgs(layout: &CardLayout) -> std::io::Result<BootImage> {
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
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("no zImage found at {KERNEL_BUILT} or {KERNEL_DOWNLOADED}")));
    };

    ensure_non_empty_file(path::Path::new(SPL_BOOT))?;
    ensure_non_empty_file(path::Path::new(BL_STAGE_2))?;
    ensure_non_empty_file(path::Path::new(DEVICE_TREE))?;
    ensure_non_empty_file(path::Path::new(kernel_path))?;

    let image = BootImage {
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

// fn find_device() -> path::Path {
//    #[cfg[target_s = "macos"]]
//     fn list_external_disks()
//
//     #[cfg(target_os = "macos")]
//     fn list_external_diskss() { // diskutil list external physical
//     }
//
//     #[cfg(target_os = "linux")]
//     fn list_external_diskss() {
//         // lsblk ...
//     }
//
//     #[cfg(not(any(target_os = "macos", target_os = "linux")))]
//     compile_error!("mkcard only supports macOS and Linux");
// }

fn run_cmd(program: &str, args: &[&str]) -> io::Result<String> {
    let out = std::process::Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(io::Error::new(io::ErrorKind::Other, format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn current_os() -> Os {
    match std::env::consts::OS {
        "macos" => Os::MacOs,
        "linux" => Os::Linux,
        other => panic!("mkcard only supports macOS and Linux (got {other})"),
    }
}

fn list_disk_macos() -> io::Result<Vec<Disk>> {
    let list = run_cmd("diskutil", &["list", "external", "physical"])?;
    let mut disks = Vec::new();

    for line in list.lines() {
        if !line.starts_with("/dev/disk") {
            continue;
        }
        let dev = match line.split_whitespace().next() {
            Some(dev) => dev,
            None => continue,
        };

        let info = run_cmd("diskutil", &["info", dev])?;
        let mut name = String::new();
        let mut size = String::new();

        for info_line in info.lines() {
            // split on finding ':'
            let Some((key, val)) = info_line.split_once(':') else {
                continue;
            };
            match key.trim() {
                "Device / Media Name" => name = val.trim().to_string(),
                "Disk Size" => {
                    // e.g. "31.9 gb (31914983424 bytes) ..." -> keep "31.9 gb"
                    size = val.split('(').next().unwrap_or(val).trim().to_string();
                }
                _ => {}
            }
        }
        disks.push(Disk { dev: dev.to_string(), size, name });
    }
    Ok(disks)
}

// This helper function was assisted by AI
fn lsblk_field<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("{key}=\"");
    let Some((_, rest)) = line.split_once(&pat) else {
        return "";
    };
    rest.split('"').next().unwrap_or("")
}

fn list_disk_linux() -> io::Result<Vec<Disk>> {
    let out = run_cmd("lsblk", &["-dnP", "-o", "NAME,TRAN,TYPE,SIZE,MODEL"])?;
    let mut disks = Vec::new();

    for line in out.lines() {
        let kind = lsblk_field(line, "TYPE");
        let tran = lsblk_field(line, "TRAN");
        let dev_name = lsblk_field(line, "NAME");

        if dev_name.is_empty() || kind != "disk" || (tran != "usb" && tran != "mmc") {
            continue;
        }

        disks.push(Disk {
            dev: format!("/dev/{dev_name}"),
            size: lsblk_field(line, "SIZE").trim().to_string(),
            name: lsblk_field(line, "MODEL").trim().to_string(),
        });
    }

    Ok(disks)
}

fn select_disk(mut disks: Vec<Disk>) -> io::Result<Disk> {
    if disks.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "No external disk found"));
    }

    for (i, dat) in disks.iter().enumerate() {
        println!("{}) {}  {}  {}", i + 1, dat.dev, dat.size, dat.name);
    }

    print!("Select disk [1-{}]: ", disks.len());
    // print! (not println!) adds no \n, so the user types on the same line as the prompt.
    // stdout only shows text on a \n, so without one the prompt would stay in the buffer.
    // flush() sends the buffer to the screen now, so the prompt shows up before read_line waits.
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    let choice: usize = input
        .trim()
        .parse()
        // |_| is rust's lambda
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Please enter a valid number"))?;

    if choice < 1 || choice > disks.len() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Selection out of range (1..={})", disks.len(),)));
    }

    Ok(disks.swap_remove(choice - 1))
}

fn confirm_disk_selection(disk: &Disk) -> io::Result<()> {
    println!();
    println!("Selected: {} ({}, {})", disk.dev, disk.name, disk.size);
    println!("WARNING: everything on {} will be overwritten!", disk.dev);

    loop {
        print!("Are you sure? (y/n): ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;

        match input.trim() {
            "y" => return Ok(()),
            "n" => return Err(io::Error::new(io::ErrorKind::Interrupted, "Aborted, nothing was written")),
            _ => println!("Please type y or n"),
        }
    }
}

fn list_external_disks(os: Os) -> io::Result<Vec<Disk>> {
    match os {
        Os::MacOs => list_disk_macos(),
        Os::Linux => list_disk_linux(),
    }
}

fn umount_disk_macos(disk: &Disk) -> io::Result<()> {
    run_cmd("diskutil", &["unmountDisk", &disk.dev])?;
    Ok(())
}

fn umount_disk_linux(disk: &Disk) -> io::Result<()> {
    // Linux has no "unmount whole disk" command, so umount every mounted partition
    let out = run_cmd("lsblk", &["-nP", "-p", "-o", "NAME,TYPE,MOUNTPOINT", &disk.dev])?;

    for line in out.lines() {
        let name = lsblk_field(line, "NAME");
        let kind = lsblk_field(line, "TYPE");
        let mountpoint = lsblk_field(line, "MOUNTPOINT");

        // skip the disk itself and partitions that aren't mounted
        if kind != "part" || mountpoint.is_empty() {
            continue;
        }

        println!("Unmounting {name} ({mountpoint})");
        run_cmd("umount", &[name])?;
    }

    Ok(())
}

fn umount_disk(os: Os, disk: &Disk) -> io::Result<()> {
    match os {
        Os::MacOs => umount_disk_macos(disk),
        Os::Linux => umount_disk_linux(disk),
    }
}

// Mac: /dev/disk4 -> /dev/rdisk4 (raw device, much faster). Linux: unchanged
fn device_path(os: Os, disk: &Disk) -> String {
    match os {
        Os::MacOs => disk.dev.replacen("/dev/disk", "/dev/rdisk", 1),
        Os::Linux => disk.dev.clone(),
    }
}

// writes one image at sector * 512, padded with 0s to whole sectors
// (/dev/rdiskN only takes whole 512 byte sectors, otherwise "Invalid argument")
fn write_image(card: &mut fs::File, name: &str, data: &[u8], sector: u64) -> io::Result<()> {
    let mut padded = data.to_vec(); // copy, so the original stays untouched
    padded.resize(data.len().div_ceil(512) * 512, 0); // round up to a multiple of 512, fill with 0
    println!("Writing {name} ({} bytes) at sector {sector}", data.len());
    card.seek(SeekFrom::Start(sector * 512))?; // jump to the byte position on the card
    card.write_all(&padded)?;
    Ok(())
}

// same code for Mac + Linux, only the device path differs
fn write_imgs(os: Os, disk: &Disk, layout: &CardLayout, image: &BootImage) -> io::Result<()> {
    let path = device_path(os, disk);
    let mut card = fs::OpenOptions::new().write(true).open(&path).map_err(|e| {
        if e.kind() == io::ErrorKind::PermissionDenied {
            io::Error::new(e.kind(), format!("can't open {path}, run with sudo"))
        } else {
            e
        }
    })?;

    write_image(&mut card, "SPL", &image.spl, layout.spl_sector)?;
    write_image(&mut card, "bootloader (stage 2)", &image.stage_2, layout.bl_sector)?;
    write_image(&mut card, "DTB", &image.dtb, layout.dtb_sector)?;
    write_image(&mut card, "zImage", &image.z_image, layout.zimage_sector)?;

    println!("Syncing (can take a few seconds)...");
    card.sync_all()?;
    Ok(())
}

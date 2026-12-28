/*
 * init - the first program Linux starts on the board (PID 1), every other program gets started by it
 *
 * Runs on the board as a normal program (user mode), it's not part of the kernel. init/Makefile builds it into build/init,
 * a static ARM program, because there's no libc on the board.
 * Its place is /sbin/init on the root file system (ext4 partition on the uSD card). The kernel mounts that partition as /
 * (root= in the bootargs) and then starts this program
 *
 * What it has to do:
 *   1. mount /proc (proc), /sys (sysfs) and /tmp (tmpfs). /dev is already mounted by the kernel (CONFIG_DEVTMPFS_MOUNT)
 *   2. set PATH (the folders where the shell looks for programs) and HOME (~)
 *   3. start the shell (/bin/sh) on the UART, and start it again if it exits
 *   4. collect dead processes: nothing gets killed, init only reads their exit code, otherwise they pile up
 *   5. never exit: if PID 1 exits, the kernel panics
 * Later: /dev/pts (for st + dwm), hostname, network, clean shutdown
 *
 * State now: writes "Hello, World!" into /hello.txt once (proof that it ran, readable on the PC without the UART), then prints
 * it every second. stdout is /dev/console, and that's UART1 (console=ttyS1 in the bootargs)
 *
 */
use std::fs::File;
use std::io::Write;
use std::{thread, time};

fn main() {
    let wait_time = time::Duration::from_secs(1);

    if let Err(e) = write_to_txt("/hello.txt", "Hello, World!\n") {
        println!("writing hello.txt failed: {e}");
    }

    loop {
        thread::sleep(wait_time);
        println!("Hello, World!");
    }
}

fn write_to_txt(path: &str, to_write: &str) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(to_write.as_bytes())?;
    file.sync_all()
}

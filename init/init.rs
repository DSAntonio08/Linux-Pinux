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
 * State now: 1 to 5 are done. Typing into the shell isn't tested yet, that needs the UART plug.
 *   - mounts /proc, /sys and /tmp with musl's mount(), Rust's standard library has no function for it. If a mount fails, init
 *     prints the error and goes on
 *   - copies /proc/mounts to /mounts.txt (proof that the mounts worked, readable on the PC without the UART)
 *   - Ethernet test, once per boot: switches eth0 on, waits 5 s, saves ip link to /net.txt and dmesg to /dmesg.txt.
 *     Stays in until the PHY works
 *   - endless loop: starts /bin/sh (a link to busybox) with PATH and HOME set, then calls musl's wait() until the shell has
 *     ended. wait() returns for any dead child and collects it, also the ones init got from a parent that died before them.
 *     Then 1 s pause (so a broken shell can't restart nonstop) and a new shell
 * println! goes to /dev/console, and that's UART1 (console=ttyS1 in the bootargs)
 *
 */
use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::fs::File;
use std::io::{self, Write};
use std::{thread, time};

unsafe extern "C" {
    fn mount(source: *const c_char, target: *const c_char, fstype: *const c_char, flags: c_ulong, data: *const c_void) -> c_int;
    fn wait(status: *mut c_int) -> c_int;
}

fn main() {
    let wait_time = time::Duration::from_secs(1);

    if let Err(e) = mount_fs(c"proc", c"/proc") {
        println!("mounting /proc failed: {e}");
    }
    if let Err(e) = mount_fs(c"sysfs", c"/sys") {
        println!("mounting /sys failed: {e}");
    }
    if let Err(e) = mount_fs(c"tmpfs", c"/tmp") {
        println!("mounting /tmp failed: {e}");
    }

    // proof that the mounts really succeeded
    match std::fs::read_to_string("/proc/mounts") {
        Ok(text) => {
            if let Err(e) = write_to_txt("/mounts.txt", &text) {
                println!("writing mounts.txt failed: {e}");
            }
        }
        Err(e) => println!("reading /proc/mounts failed: {e}"),
    }

    match std::process::Command::new("/bin/sh")
        .args(["-c", "busybox ip link set eth0 up; busybox sleep 5; busybox ip link > /net.txt; dmesg > /dmesg.txt; busybox sync"])
        .env("PATH", "/bin:/sbin")
        .env("HOME", "/")
        .status()
    {
        Ok(status) => println!("Ethernet test ended: {status}"),
        Err(e) => println!("starting the Ethernet test failed: {e}"),
    }

    // important - PID 1 cannot exit otherwise - Kernel Panic
    loop {
        // start the shell
        let shell_pid = match std::process::Command::new("/bin/sh").env("PATH", "/bin:/sbin").env("HOME", "/").spawn() {
            Ok(child) => child.id() as c_int,
            Err(e) => {
                println!("starting the shell failed: {e}");
                thread::sleep(wait_time);
                continue;
            }
        };

        // wait until the shell ends, collect dead processes on the way
        loop {
            let pid = unsafe { wait(std::ptr::null_mut()) };
            if pid == shell_pid || pid == -1 {
                break;
            }
        }
        thread::sleep(wait_time);
    }
}

fn write_to_txt(path: &str, to_write: &str) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(to_write.as_bytes())?;
    file.sync_all()
}

fn mount_fs(fstype: &CStr, dir: &CStr) -> io::Result<()> {
    let ret = unsafe { mount(fstype.as_ptr(), dir.as_ptr(), fstype.as_ptr(), 0, std::ptr::null()) };
    if ret == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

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
 *   6. set the hostname (olivepi)
 *   7. clean shutdown: end all programs, save everything, then power off or restart
 * Later: /dev/pts + a real terminal for the shell (with dwm / dwl), network
 *
 * State now: 1 to 7 are done. Typing into the shell isn't tested yet, that needs the UART plug.
 *   - mounts /proc, /sys and /tmp with musl's mount(), Rust's standard library has no function for it. If a mount fails, init
 *     prints the error and goes on
 *   - copies /proc/mounts to /mounts.txt (proof that the mounts worked, readable on the PC without the UART)
 *   - Ethernet test, once per boot: switches eth0 on, waits 5 s, saves ip link to /net.txt and dmesg to /dmesg.txt.
 *     Also saves the hostname to /hostname.txt. Stays in until the PHY works
 *   - endless loop: starts /bin/sh (a link to busybox) with PATH and HOME set, then calls musl's wait() until the shell has
 *     ended. wait() returns for any dead child and collects it, also the ones init got from a parent that died before them.
 *     Then 1 s pause (so a broken shell can't restart nonstop) and a new shell
 *   - clean shutdown: busybox's poweroff sends SIGUSR2 to init, reboot sends SIGTERM. on_signal only remembers the number,
 *     siginterrupt() makes wait() wake up (returns -1), the top of the loop then calls shutdown(): SIGTERM to all programs,
 *     2 s later SIGKILL, sync, make / read-only, reboot(). init is the same on every board: the kernel knows from the device
 *     tree if it can cut the power. The V1 board can't, Linux just stops there and I pull the plug
 * println! goes to /dev/console, and that's UART1 (console=ttyS1 in the bootargs)
 *
 */

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::fs::File;
use std::io::{self, Write};
use std::sync::atomic::{AtomicI32, Ordering};
use std::{thread, time};

unsafe extern "C" {
    fn mount(source: *const c_char, target: *const c_char, fstype: *const c_char, flags: c_ulong, data: *const c_void) -> c_int;
    fn wait(status: *mut c_int) -> c_int;
    fn sethostname(name: *const c_char, len: usize) -> c_int;
    fn signal(signum: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn siginterrupt(signum: c_int, flag: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn sync();
    fn reboot(cmd: c_int) -> c_int;
}

extern "C" fn on_signal(signum: c_int) {
    SIGNAL.store(signum, Ordering::Relaxed);
}

const SIGUSR2: c_int = 12; // poweroff
const SIGTERM: c_int = 15; // reboot
static SIGNAL: AtomicI32 = AtomicI32::new(0);
const SIGKILL: c_int = 9;
const MS_RDONLY: c_ulong = 1; // read-only
const MS_REMOUNT: c_ulong = 32; // change a mount that already exists
const RB_AUTOBOOT: c_int = 0x01234567; // restart
const RB_POWER_OFF: c_int = 0x4321fedc; // power off

fn main() {
    unsafe {
        signal(SIGUSR2, on_signal); // when signal 12 comes, call on_signal
        siginterrupt(SIGUSR2, 1); // and wake up from wait()
        signal(SIGTERM, on_signal);
        siginterrupt(SIGTERM, 1);
    }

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

    if let Err(e) = set_hostname(c"olivepi") {
        println!("setting hostname failed: {e}");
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
        .args([
            "-c",
            "busybox hostname > /hostname.txt; busybox ip link set eth0 up; busybox sleep 5; busybox ip link > /net.txt; dmesg > /dmesg.txt; busybox sync",
        ])
        .env("PATH", "/bin:/sbin")
        .env("HOME", "/")
        .status()
    {
        Ok(status) => println!("Ethernet test ended: {status}"),
        Err(e) => println!("starting the Ethernet test failed: {e}"),
    }

    // important - PID 1 cannot exit otherwise - Kernel Panic
    loop {
        let sig = SIGNAL.load(Ordering::Relaxed);
        if sig != 0 {
            shutdown(sig);
        }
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

fn set_hostname(name: &CStr) -> io::Result<()> {
    let ret = unsafe { sethostname(name.as_ptr(), name.to_bytes().len()) };
    if ret == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn shutdown(sig: c_int) -> ! {
    println!("shutting down");
    unsafe { kill(-1, SIGTERM) }; // -1 = everyone except init: "please end"
    thread::sleep(time::Duration::from_secs(2)); // time to save files
    unsafe { kill(-1, SIGKILL) };
    thread::sleep(time::Duration::from_secs(1));

    unsafe { sync() }; // write everything to the card

    // make / read-only, so the file system is clean
    let ret = unsafe { mount(std::ptr::null(), c"/".as_ptr(), std::ptr::null(), MS_REMOUNT | MS_RDONLY, std::ptr::null()) };
    if ret != 0 {
        println!("making / read-only failed: {}", io::Error::last_os_error());
    }

    let cmd = if sig == SIGUSR2 { RB_POWER_OFF } else { RB_AUTOBOOT };
    unsafe { reboot(cmd) };
    println!("reboot failed: {}", io::Error::last_os_error());

    loop {
        thread::sleep(time::Duration::from_secs(1)); // only if reboot() failed: PID 1 must never exit
    }
}

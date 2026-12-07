//! A process per site (docs/security.md ส1). Servo starts this same program again for each
//! site's pages with `--content-process TOKEN` (Servo's `multiprocess` mode); that process runs
//! only Servo, never the window, and it ends when the browser that started it ends, however the
//! browser ends (closed, crashed, killed), so no site's process is ever left behind.
//!
//! The browser tells its children who it is through one environment variable, which a child of
//! Servo's inherits with the rest of the environment:
//! - on Windows, the number of a handle to the browser's own process, made inheritable (a handle,
//!   not a process id: a process id can be given to another program once the browser has ended);
//!   the child waits on it and ends when it is signalled. Other programs the browser starts (a
//!   new window, the updater, a downloaded file opened) only inherit a handle they never use, and
//!   live on after the browser, as they should; a job object would have killed them too;
//! - on Linux, the browser's process id: the child asks the kernel for SIGKILL when its parent
//!   ends (`PR_SET_PDEATHSIG`), then checks the parent has not already ended before it asked.

/// The environment variable that carries the browser to its children.
const PARENT: &str = "PHAI_BROWSER_PARENT";

/// Whether sites run in processes of their own: yes, unless `PHAI_ONE_PROCESS=1` (to compare, or
/// on a machine where it is not wanted).
pub fn per_site() -> bool {
    std::env::var("PHAI_ONE_PROCESS").map_or(true, |v| v != "1")
}

/// In the browser, before Servo starts: what its children are to watch.
pub fn as_parent() {
    if !per_site() {
        return;
    }
    if let Some(me) = own_mark() {
        // SAFETY: at the start of main, before any other thread reads the environment
        unsafe { std::env::set_var(PARENT, me) };
    }
}

/// In a site's process (`--content-process TOKEN`): end with the browser, then run Servo's part.
pub fn run_child(token: String) {
    // not handed on to anything this process might start
    let parent = std::env::var(PARENT).ok();
    // SAFETY: the first thing this process does, one thread
    unsafe { std::env::remove_var(PARENT) };
    if let Some(parent) = parent {
        end_with(&parent);
    }
    // the CSS this process reads is read as in the browser's own
    crate::page::style_switches();
    servo::run_content_process(token);
}

#[cfg(windows)]
mod os {
    use std::ffi::c_void;

    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn DuplicateHandle(
            source_process: *mut c_void,
            source: *mut c_void,
            target_process: *mut c_void,
            target: *mut *mut c_void,
            access: u32,
            inherit: i32,
            options: u32,
        ) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: u32 = 0;

    /// A handle to this process that children inherit, only to wait on: its number.
    pub fn own_mark() -> Option<String> {
        let mut h: *mut c_void = std::ptr::null_mut();
        // SAFETY: the current process's pseudo handle, duplicated into this same process
        let ok = unsafe { DuplicateHandle(GetCurrentProcess(), GetCurrentProcess(), GetCurrentProcess(), &mut h, SYNCHRONIZE, 1, 0) };
        (ok != 0 && !h.is_null()).then(|| (h as usize).to_string())
    }

    /// A thread that ends this process when the handle `mark` (inherited) is signalled.
    pub fn end_with(mark: &str) {
        let Ok(n) = mark.parse::<usize>() else { return };
        let handle = n as *mut c_void;
        let watched = handle as usize;
        let started = std::thread::Builder::new().name("ParentWatch".into()).spawn(move || {
            // SAFETY: an inherited handle with SYNCHRONIZE access; a wrong number fails the wait
            let r = unsafe { WaitForSingleObject(watched as *mut c_void, INFINITE) };
            if r == WAIT_OBJECT_0 {
                std::process::exit(0);
            }
        });
        if started.is_err() {
            // no thread to watch with: a site's process that could outlive the browser is not run
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "linux")]
mod os {
    extern "C" {
        fn prctl(option: i32, ...) -> i32;
        fn getppid() -> i32;
        fn getpid() -> i32;
    }
    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGKILL: i32 = 9;

    /// This process's id.
    pub fn own_mark() -> Option<String> {
        // SAFETY: no arguments, cannot fail
        Some(unsafe { getpid() }.to_string())
    }

    /// SIGKILL when the parent ends; at once if it already has.
    pub fn end_with(mark: &str) {
        let Ok(parent) = mark.parse::<i32>() else { return };
        // SAFETY: plain system calls on this process
        unsafe {
            prctl(PR_SET_PDEATHSIG, SIGKILL as std::ffi::c_ulong);
            if getppid() != parent {
                std::process::exit(0);
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod os {
    pub fn own_mark() -> Option<String> {
        None
    }
    pub fn end_with(_mark: &str) {}
}

use os::{end_with, own_mark};

#[cfg(test)]
mod tests {
    #[test]
    fn a_child_ignores_a_mark_it_cannot_read() {
        // nothing to watch, nothing done (a mark that is not a number)
        super::end_with("not a number");
        super::end_with("");
    }

    #[test]
    fn the_browser_has_a_mark_to_give() {
        assert!(super::own_mark().is_some_and(|m| m.parse::<u64>().is_ok()));
    }
}

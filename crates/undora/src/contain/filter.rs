//! Keeps an extension away from two parts of the kernel that no wall of a room divides or counts.
//!
//! The rings of keys belong to a person and not to a room: a program in there could read the passwords that others
//! keep in them. And the old shared memory stays there when nobody holds it, so that nobody can say whose it is.

use std::ffi::{c_int, c_long, c_ulong};
use std::io::{Error, Result};

unsafe extern "C" {
    fn prctl(option: c_int, ...) -> c_int;
}
const PR_SET_SECCOMP: c_int = 22;
const PR_SET_NO_NEW_PRIVS: c_int = 38;
const SECCOMP_MODE_FILTER: c_ulong = 2;

/// The processor as the kernel calls it, and the numbers there of `add_key`, `request_key`, `keyctl` and `shmget`.
#[cfg(target_arch = "x86_64")]
const HERE: (u32, [c_long; 4]) = (0xC000_003E, [248, 249, 250, 29]);
#[cfg(target_arch = "aarch64")]
const HERE: (u32, [c_long; 4]) = (0xC000_00B7, [217, 218, 219, 194]);

/// The numbers of the first three for all programs that can run here: beside those of this processor there are those
/// of 32 bits, which a program of 64 bits can call as well.
#[cfg(target_arch = "x86_64")]
const KEYS: [(u32, [u32; 3]); 2] = [(0xC000_003E, [248, 249, 250]), (0x4000_0003, [286, 287, 288])];
#[cfg(target_arch = "aarch64")]
const KEYS: [(u32, [u32; 3]); 2] = [(0xC000_00B7, [217, 218, 219]), (0x4000_0028, [309, 310, 311])];

/// `struct sock_filter`: one step of the filter.
#[repr(C)]
struct Step {
    code: u16,
    yes: u8,
    no: u8,
    value: u32,
}

/// `struct sock_fprog`.
#[repr(C)]
struct Steps {
    count: u16,
    first: *const Step,
}

/// Steps: takes a number out of what is known about the call, compares it, and says what happens.
const LOAD: u16 = 0x20;
const IS: u16 = 0x15;
const IS_FROM: u16 = 0x35;
const AND: u16 = 0x54;
const SAY: u16 = 0x06;
/// Where the number of the call and that of the processor stand.
const CALL: u32 = 0;
const PROCESSOR: u32 = 4;
const YES: u32 = 0x7FFF_0000;
const END: u32 = 0x8000_0000;
/// As if the kernel did not have it.
const NOT_THERE: u32 = 0x0005_0000 | 38;
/// From here on the same calls have a second number on `x86_64`.
const SECOND: u32 = 0x4000_0000;

fn steps() -> Vec<Step> {
    let step = |code, yes, no, value| Step { code, yes, no, value };
    let (processor, calls) = HERE;
    // Programs for another processor have other numbers.
    let mut all = vec![
        step(LOAD, 0, 0, PROCESSOR),
        step(IS, 1, 0, processor),
        step(SAY, 0, 0, END),
        step(LOAD, 0, 0, CALL),
        step(IS_FROM, 0, 1, SECOND),
        step(SAY, 0, 0, NOT_THERE),
    ];
    for call in calls {
        all.push(step(IS, 0, 1, call as u32));
        all.push(step(SAY, 0, 0, NOT_THERE));
    }
    all.push(step(SAY, 0, 0, YES));
    all
}

/// The filter for a program of the person, in the way that Bubblewrap reads it. It takes the keys away and nothing
/// else: the old shared memory is one of the room, and programs of 32 bits go on.
pub fn for_programs() -> Vec<u8> {
    let step = |code, yes, no, value| Step { code, yes, no, value };
    let mut all = Vec::new();
    for (processor, calls) in KEYS {
        // Whoever calls in another way goes on behind the calls of this one.
        all.extend([step(LOAD, 0, 0, PROCESSOR), step(IS, 0, 5, processor)]);
        // The second numbers, of x32, are the same with one bit more.
        all.extend([step(LOAD, 0, 0, CALL), step(AND, 0, 0, !SECOND)]);
        all.push(step(IS_FROM, 0, 2, calls[0]));
        all.push(step(IS_FROM, 1, 0, calls[2] + 1));
        all.push(step(SAY, 0, 0, NOT_THERE));
    }
    all.push(step(SAY, 0, 0, YES));
    let bytes = |step: &Step| {
        let (code, value) = (step.code.to_ne_bytes(), step.value.to_ne_bytes());
        [code[0], code[1], step.yes, step.no, value[0], value[1], value[2], value[3]]
    };
    all.iter().flat_map(bytes).collect()
}

/// Puts this thread, and all that it starts, behind the filter for ever.
pub fn enter() -> Result<()> {
    let steps = steps();
    put(&Steps { count: steps.len() as u16, first: steps.as_ptr() })
}

fn put(all: &Steps) -> Result<()> {
    let (yes, no) = (1 as c_ulong, 0 as c_ulong);
    // SAFETY: the kernel only reads the steps, and checks them. It wants the first one before the second.
    let is_done = unsafe {
        prctl(PR_SET_NO_NEW_PRIVS, yes, no, no, no) == 0
            && prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &raw const *all) == 0
    };
    if is_done { Ok(()) } else { Err(Error::last_os_error()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn syscall(number: c_long, ...) -> c_long;
    }

    /// What a program of 32 bits hears from the kernel. One of 64 bits can call in that way too.
    #[cfg(target_arch = "x86_64")]
    fn call_32(number: i32) -> i32 {
        let mut answer = number;
        // SAFETY: with nothing but zeros the calls here change nothing.
        unsafe {
            std::arch::asm!(
                "push rbx", "xor ebx, ebx", "int 0x80", "pop rbx",
                inout("eax") answer, in("ecx") 0, in("edx") 0, in("esi") 0, in("edi") 0,
                out("r8") _, out("r9") _, out("r10") _, out("r11") _
            );
        }
        answer
    }

    #[test]
    fn a_program_of_the_person_goes_on_without_the_keys() {
        // Only that thread is behind it.
        let behind = std::thread::spawn(|| {
            let steps = for_programs();
            put(&Steps { count: (steps.len() / 8) as u16, first: steps.as_ptr().cast() }).unwrap();
            let call = |number: c_long| {
                // SAFETY: with nothing but zeros each of them only fails, or tells a number.
                let answer = unsafe { syscall(number, 0 as c_long, 0 as c_long, 0 as c_long, 0 as c_long) };
                (answer, Error::last_os_error().raw_os_error())
            };
            for number in KEYS[0].1 {
                assert_eq!(call(number.into()), (-1, Some(38)), "{number}");
            }
            #[cfg(target_arch = "x86_64")]
            {
                // The second numbers, where the kernel has them or not.
                for number in KEYS[0].1 {
                    assert_eq!(call((number | SECOND).into()), (-1, Some(38)), "{number}");
                }
                if std::path::Path::new("/proc/sys/abi/vsyscall32").exists() {
                    assert_eq!(KEYS[1].1.map(|number| call_32(number as i32)), [-38; 3]);
                    // Who one is: everything else goes on.
                    assert_eq!(call_32(20), std::process::id() as i32);
                } else {
                    let note = "NOT TESTED: this kernel runs no programs of 32 bits\n";
                    std::io::Write::write_all(&mut std::io::stderr(), note.as_bytes()).unwrap();
                }
            }
            // The old shared memory is one of the room, so it stays.
            assert_ne!(call(HERE.1[3]).1, Some(38));
            std::process::Command::new("true").status().unwrap().success()
        });
        assert!(behind.join().unwrap());
    }

    #[test]
    fn the_keys_of_the_person_are_not_there() {
        // Only that thread is behind it.
        let behind = std::thread::spawn(|| {
            enter().unwrap();
            for call in HERE.1 {
                // SAFETY: with nothing but zeros each of them only fails.
                let answer =
                    unsafe { syscall(call, 0 as c_long, 0 as c_long, 0 as c_long, 0 as c_long, 0 as c_long) };
                assert_eq!((answer, Error::last_os_error().raw_os_error()), (-1, Some(38)), "{call}");
            }
            // Everything else goes on, also in programs that start from here.
            std::process::Command::new("true").status().unwrap().success()
        });
        assert!(behind.join().unwrap());
    }
}

//! Points single functions of the game somewhere else, and back again. Only used for split screen:
//! in a hidden copy from the moment it starts, and in your own game while there's more than one
//! player. Nothing in the game's files changes, and no code is written over in your own game.

use std::ffi::{c_void, CStr};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A library that's loaded already. 0 if it isn't.
pub fn module(name: &str) -> usize {
    unsafe { GetModuleHandleW(wide(name).as_ptr()) as usize }
}

pub fn function(library: &str, name: &CStr) -> Option<usize> {
    let library = module(library);
    if library == 0 {
        return None;
    }
    unsafe { GetProcAddress(library as _, name.as_ptr() as _).map(|f| f as usize) }
}

/// Is this inside a program file that's loaded?
pub fn is_code(at: usize) -> bool {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT};
    let mut module = std::ptr::null_mut();
    at > 0xFFFF && unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, at as *const u16, &mut module) } != 0
}

/// Writes one pointer, also where the game's files say it's read only.
pub unsafe fn write(at: *mut usize, value: usize) -> Option<usize> {
    let mut was = 0;
    if VirtualProtect(at as _, 8, PAGE_READWRITE, &mut was) == 0 {
        return None;
    }
    let old = (*(at as *const std::sync::atomic::AtomicUsize)).swap(value, std::sync::atomic::Ordering::SeqCst);
    VirtualProtect(at as _, 8, was, &mut was);
    Some(old)
}

/// The place where a loaded library keeps the address of a function it uses from another one.
pub unsafe fn import(library: usize, function: &str) -> Option<*mut usize> {
    find(library, |_, name| matches!(name, Name::Text(n) if n.to_bytes() == function.as_bytes()))
}

/// The same for one that's only known by its number there.
pub unsafe fn import_number(library: usize, from: &str, number: u16) -> Option<*mut usize> {
    find(library, |dll, name| matches!(name, Name::Number(n) if n == number) && dll.to_bytes().eq_ignore_ascii_case(from.as_bytes()))
}

enum Name<'a> {
    Text(&'a CStr),
    Number(u16),
}

unsafe fn find(library: usize, is: impl Fn(&CStr, Name) -> bool) -> Option<*mut usize> {
    let size = crate::image_size(library)?;
    let u32_at = |at: usize| (at + 4 <= size).then(|| std::ptr::read_unaligned((library + at) as *const u32) as usize);
    let u64_at = |at: usize| (at + 8 <= size).then(|| std::ptr::read_unaligned((library + at) as *const u64));
    let pe = u32_at(0x3C)?;
    let mut entry = u32_at(pe + 24 + 112 + 8)?;
    if entry == 0 {
        return None;
    }
    loop {
        let (names, name, places) = (u32_at(entry)?, u32_at(entry + 12)?, u32_at(entry + 16)?);
        if name == 0 {
            return None;
        }
        if name >= size {
            return None;
        }
        let dll = CStr::from_ptr((library + name) as *const _);
        let names = if names == 0 { places } else { names };
        for i in 0.. {
            let at = u64_at(names + 8 * i)?;
            if at == 0 {
                break;
            }
            let by_number = at >> 63 != 0;
            // Not a name inside this file.
            if !by_number && at as usize + 2 >= size {
                continue;
            }
            let name = if by_number { Name::Number(at as u16) } else { Name::Text(CStr::from_ptr((library + at as usize + 2) as *const _)) };
            if is(dll, name) {
                return Some((library + places + 8 * i) as *mut usize);
            }
        }
        entry += 20;
    }
}

/// Every call of `function` that this library makes goes to `to` from now on. Returns where it went before.
pub unsafe fn redirect(library: usize, function: &str, to: usize) -> Option<usize> {
    write(import(library, function)?, to)
}

/// For a hidden copy only: whoever calls this function gets `to`. The function itself is gone after this.
pub unsafe fn replace(target: usize, to: usize) -> bool {
    let mut code = [0x48u8, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0]; // mov rax, to; jmp rax
    code[2..10].copy_from_slice(&(to as u64).to_le_bytes());
    let mut was = 0;
    if VirtualProtect(target as _, code.len(), PAGE_EXECUTE_READWRITE, &mut was) == 0 {
        return false;
    }
    std::ptr::copy_nonoverlapping(code.as_ptr(), target as *mut u8, code.len());
    VirtualProtect(target as *const c_void, code.len(), was, &mut was);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "system" fn seven() -> u32 {
        7
    }

    #[test]
    fn an_import_goes_somewhere_else_and_back() {
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        unsafe {
            let real = GetCurrentProcessId();
            let me = GetModuleHandleW(std::ptr::null()) as usize;
            let was = redirect(me, "GetCurrentProcessId", seven as *const () as usize).expect("this program uses it");
            assert_eq!(GetCurrentProcessId(), 7);
            assert_eq!(redirect(me, "GetCurrentProcessId", was), Some(seven as *const () as usize));
            assert_eq!(GetCurrentProcessId(), real);
            assert!(redirect(me, "ThereIsNoFunctionLikeThis", was).is_none() && redirect(0, "x", was).is_none());
        }
    }
}

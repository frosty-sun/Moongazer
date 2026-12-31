// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! Windows calls for the toolbox's game launch: ending and waiting on the
//! game's process, its window, the shared memory the Island enhancements read
//! their settings from, and opening a program or URI the way the shell does.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WAIT_TIMEOUT};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsWindowVisible, SW_SHOWNORMAL,
};
use windows_sys::core::BOOL;

use super::wide;

fn open(pid: u32, rights: u32) -> io::Result<OwnedHandle> {
    // SAFETY: a process ID and an access mask; the handle, if any, is ours alone.
    let handle = unsafe { OpenProcess(rights, 0, pid) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call above opened the handle for this caller.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Asks Windows to end the game's process `pid`.
pub fn terminate(pid: u32) -> io::Result<()> {
    let process = open(pid, PROCESS_TERMINATE)?;
    // SAFETY: the handle was opened for PROCESS_TERMINATE; the exit code is 0.
    if unsafe { TerminateProcess(process.as_raw_handle(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Waits up to `wait` for process `pid` to end: true once it has, or when it
/// is gone already (its handle cannot be opened); false at the timeout.
pub fn exited(pid: u32, wait: Duration) -> bool {
    let Ok(process) = open(pid, PROCESS_SYNCHRONIZE) else {
        return true;
    };
    let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: the handle is a process handle this function opened.
    !matches!(
        unsafe { WaitForSingleObject(process.as_raw_handle(), millis) },
        WAIT_TIMEOUT
    )
}

/// The process of the window in front; 0 when there is none.
pub fn foreground_pid() -> u32 {
    // SAFETY: takes no arguments.
    let window = unsafe { GetForegroundWindow() };
    let mut pid = 0;
    // SAFETY: `window` is a window handle, or null, which the call accepts;
    // `pid` outlives the call.
    unsafe { GetWindowThreadProcessId(window, &raw mut pid) };
    pid
}

struct WindowSearch {
    pid: u32,
    found: bool,
}

unsafe extern "system" fn visible_titled_window(window: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `&mut WindowSearch` the caller keeps alive for
    // the whole enumeration.
    let search = unsafe { &mut *(lparam as *mut WindowSearch) };
    // SAFETY: `window` is a window handle Windows hands out during the
    // enumeration, and both calls only read from it.
    let visible =
        unsafe { IsWindowVisible(window) } != 0 && unsafe { GetWindowTextLengthW(window) } > 0;
    if visible {
        let mut pid = 0;
        // SAFETY: as above; `pid` outlives the call.
        unsafe { GetWindowThreadProcessId(window, &raw mut pid) };
        if pid == search.pid {
            search.found = true;
            return 0;
        }
    }
    1
}

/// Whether process `pid` owns a visible window with a title: the game's main
/// window, once Unity made it.
pub fn has_visible_window(pid: u32) -> bool {
    let mut search = WindowSearch { pid, found: false };
    // SAFETY: the callback touches only `search`, which outlives the
    // synchronous enumeration.
    unsafe {
        EnumWindows(
            Some(visible_titled_window),
            (&mut search as *mut WindowSearch) as LPARAM,
        )
    };
    search.found
}

/// A named block of shared memory, as the Island DLL expects: created or
/// opened by name, zeroed on first creation, unmapped when dropped.
pub struct SharedMapping {
    _handle: OwnedHandle,
    // The mapped address as a number, so the mapping moves between threads
    // without a raw pointer in the struct.
    view: usize,
    len: usize,
}

impl SharedMapping {
    pub fn create(name: &str, len: usize) -> io::Result<Self> {
        let name = wide(name);
        // SAFETY: a page-file backed mapping takes no file and the default
        // attributes; `name` is NUL-terminated and alive; the size fits the
        // low word, as the callers pass 1 KiB.
        let handle = unsafe {
            CreateFileMappingW(
                windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                len as u32,
                name.as_ptr(),
            )
        };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call above created the handle for this caller.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        // SAFETY: the handle is a mapping of `len` bytes, mapped whole for
        // reading and writing.
        let view = unsafe {
            MapViewOfFile(
                handle.as_raw_handle(),
                FILE_MAP_READ | FILE_MAP_WRITE,
                0,
                0,
                len,
            )
        };
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mapping = Self {
            _handle: handle,
            view: view.Value as usize,
            len,
        };
        // SAFETY: the view is `len` writable bytes this mapping keeps mapped;
        // the DLL reads it only after the library is loaded, which is later.
        unsafe { std::ptr::write_bytes(mapping.ptr(), 0, len) };
        Ok(mapping)
    }

    fn ptr(&self) -> *mut u8 {
        self.view as *mut u8
    }

    /// Replaces the first bytes of the mapping with a copy of `value`.
    pub fn write<T: Copy>(&self, value: &T) {
        debug_assert!(size_of::<T>() <= self.len);
        // SAFETY: the view holds `self.len` writable bytes, a T fits, and the
        // copy is one operation, so the DLL never sees half a value.
        unsafe { std::ptr::copy_nonoverlapping(value as *const T, self.ptr().cast::<T>(), 1) }
    }

    /// A copy of the first bytes of the mapping, as a `T`.
    pub fn read<T: Copy>(&self) -> T {
        debug_assert!(size_of::<T>() <= self.len);
        // SAFETY: the view holds `self.len` readable bytes and a T fits; the
        // DLL writes the whole of the prefix it reports in one go.
        unsafe { self.ptr().cast::<T>().read() }
    }

    /// The mapped memory as a shared structure the owner can update in place.
    ///
    /// The view stays mapped for as long as this mapping; callers keep it on
    /// one thread and synchronise with the reader before releasing it.
    pub fn as_mut<T>(&mut self) -> *mut T {
        debug_assert!(size_of::<T>() <= self.len);
        self.ptr().cast::<T>()
    }

    /// The mapped memory as a shared structure, for reading status fields.
    pub fn as_ref<T>(&self) -> *const T {
        debug_assert!(size_of::<T>() <= self.len);
        self.ptr().cast::<T>()
    }
}

impl Drop for SharedMapping {
    fn drop(&mut self) {
        // SAFETY: the view is still mapped; the handle closes after this.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.ptr().cast(),
            })
        };
    }
}

/// Has the shell open `target`, a file or a URI such as `bettergi://start`,
/// without asking anything; true when the shell took it.
pub fn open_target(target: &str) -> bool {
    let target = wide(target);
    let verb = wide("open");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>()
            .try_into()
            .unwrap_or(u32::MAX),
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: target.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..SHELLEXECUTEINFOW::default()
    };
    // SAFETY: `info` has the correct size and both strings outlive the
    // synchronous call.
    unsafe { ShellExecuteExW(&raw mut info) != 0 }
}

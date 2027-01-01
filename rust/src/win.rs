use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{SYSTEMTIME, HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OPENFILENAMEW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_PATHMUSTEXIST,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, SendMessageW, SystemParametersInfoW, ICON_BIG, ICON_SMALL,
    SPI_GETWORKAREA, SW_SHOWNORMAL, WM_SETICON,
};

const APP_ICON: &[u8] = include_bytes!("../assets/app.ico");
const CF_UNICODETEXT: u32 = 13;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut _ as *mut _, 0) };
    if ok != 0 {
        Some((rect.left, rect.top, rect.right, rect.bottom))
    } else {
        None
    }
}

pub fn set_dark_titlebar(hwnd: isize) {
    let flag: i32 = 1;
    unsafe {
        DwmSetWindowAttribute(hwnd as HWND, 20, &flag as *const i32 as *const _, 4);
    }
}

fn pick_png_icon(ico: &[u8], want: i32) -> Option<(i32, i32, &[u8])> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<(i32, &[u8])> = None;
    for i in 0..count {
        let off = 6 + i * 16;
        if off + 16 > ico.len() {
            break;
        }
        let w = if ico[off] == 0 { 256 } else { ico[off] as i32 };
        let size = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]) as usize;
        let img_off = u32::from_le_bytes([ico[off + 12], ico[off + 13], ico[off + 14], ico[off + 15]]) as usize;
        if img_off + size > ico.len() {
            continue;
        }
        let score = (w - want).abs();
        let better = match &best {
            None => true,
            Some((bw, _)) => score < (*bw - want).abs(),
        };
        if better {
            best = Some((w, &ico[img_off..img_off + size]));
        }
    }
    best.map(|(w, data)| (w, w, data))
}

pub fn set_window_icon(hwnd: isize) {
    if let Some((w, h, png)) = pick_png_icon(APP_ICON, 48) {
        unsafe {
            let hicon = CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x00030000, w, h, 0);
            if !hicon.is_null() {
                SendMessageW(hwnd as HWND, WM_SETICON, ICON_BIG as usize, hicon as isize);
                SendMessageW(hwnd as HWND, WM_SETICON, ICON_SMALL as usize, hicon as isize);
            }
        }
    }
}

pub fn open_file_dialog(owner: isize, initial_dir: Option<&Path>) -> Option<String> {
    let filter: Vec<u16> = "HTML Files\0*.html;*.htm\0All Files\0*.*\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Select HTML File\0".encode_utf16().collect();
    let init = initial_dir.map(|p| wide(OsStr::new(&p.to_string_lossy().replace('/', "\\"))));
    let mut buf = vec![0u16; 32768];
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as HWND;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = init.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null());
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub fn copy_to_clipboard(text: &str) -> bool {
    let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = data.len() * 2;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(hmem);
        let res = SetClipboardData(CF_UNICODETEXT, hmem);
        CloseClipboard();
        !res.is_null()
    }
}

pub fn open_external(url: &str) {
    let op = wide(OsStr::new("open"));
    let file = wide(OsStr::new(url));
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn now_hms() -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
    }
}

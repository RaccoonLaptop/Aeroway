//! Один экземпляр Aeroway: повторный запуск после установщика не открывает второе окно.

#[cfg(windows)]
use std::sync::Mutex;

#[cfg(windows)]
static INSTANCE_MUTEX: Mutex<Option<isize>> = Mutex::new(None);

/// Захватывает глобальный mutex процесса.
///
/// Возвращает `false`, если Aeroway уже запущен. На не-Windows всегда `true`.
pub fn acquire(preview: bool) -> bool {
    #[cfg(windows)]
    {
        windows_acquire(preview)
    }
    #[cfg(not(windows))]
    {
        let _ = preview;
        true
    }
}

#[cfg(windows)]
fn windows_acquire(preview: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name = mutex_name(preview);
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, wide.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return false;
        }
        if let Ok(mut slot) = INSTANCE_MUTEX.lock() {
            *slot = Some(handle as isize);
        }
        true
    }
}

#[cfg(any(windows, test))]
fn mutex_name(preview: bool) -> &'static str {
    if preview {
        "Global\\Aeroway_Preview_SingleInstance"
    } else {
        "Global\\Aeroway_SingleInstance"
    }
}

#[cfg(test)]
mod tests {
    use super::mutex_name;

    #[test]
    fn production_and_preview_use_distinct_mutex_names() {
        assert_eq!(mutex_name(false), "Global\\Aeroway_SingleInstance");
        assert_eq!(mutex_name(true), "Global\\Aeroway_Preview_SingleInstance");
        assert_ne!(mutex_name(false), mutex_name(true));
    }
}

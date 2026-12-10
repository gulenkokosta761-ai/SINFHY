// language: Rust, package: sinfhy — шифрование локального файла состояния через Windows DPAPI
#[cfg(windows)]
mod imp {
    use base64::Engine;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const DataBlob,
            sz_data_descr: *const u16,
            optional_entropy: *const DataBlob,
            reserved: *const core::ffi::c_void,
            prompt_struct: *const core::ffi::c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            optional_entropy: *const DataBlob,
            reserved: *const core::ffi::c_void,
            prompt_struct: *const core::ffi::c_void,
            flags: u32,
            data_out: *mut DataBlob,
        ) -> i32;
        fn LocalFree(h: isize) -> isize;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn encrypt(plain: &str) -> Option<String> {
        let src = plain.as_bytes();
        let mut blob_in = DataBlob {
            cb_data: src.len() as u32,
            pb_data: src.as_ptr() as *mut u8,
        };
        let mut blob_out = DataBlob { cb_data: 0, pb_data: std::ptr::null_mut() };
        let ok = unsafe {
            CryptProtectData(
                &blob_in,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 || blob_out.pb_data.is_null() {
            return None;
        }
        let slice = unsafe { std::slice::from_raw_parts(blob_out.pb_data, blob_out.cb_data as usize) };
        let encoded = base64::engine::general_purpose::STANDARD.encode(slice);
        unsafe { LocalFree(blob_out.pb_data as isize) };
        Some(encoded)
    }

    pub fn decrypt(encoded: &str) -> Option<String> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).ok()?;
        let mut blob_in = DataBlob {
            cb_data: bytes.len() as u32,
            pb_data: bytes.as_ptr() as *mut u8,
        };
        let mut blob_out = DataBlob { cb_data: 0, pb_data: std::ptr::null_mut() };
        let ok = unsafe {
            CryptUnprotectData(
                &blob_in,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 || blob_out.pb_data.is_null() {
            return None;
        }
        let slice = unsafe { std::slice::from_raw_parts(blob_out.pb_data, blob_out.cb_data as usize) };
        let decoded = String::from_utf8_lossy(slice).into_owned();
        unsafe { LocalFree(blob_out.pb_data as isize) };
        Some(decoded)
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn encrypt(plain: &str) -> Option<String> {
        Some(plain.to_string())
    }
    pub fn decrypt(encoded: &str) -> Option<String> {
        Some(encoded.to_string())
    }
}

pub use imp::{decrypt, encrypt};

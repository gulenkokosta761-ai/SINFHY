// language: Rust, package: sinfhy — системный прокси Windows (реестр WinINET) + no-op заглушки
#[cfg(windows)]
mod imp {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    fn refresh() {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Networking::WinINet::{
                InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
            };
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null(), 0);
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
        }
    }

    pub fn set_proxy(port: u16) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(KEY, winreg::enums::KEY_SET_VALUE)
            .map_err(|e| e.to_string())?;
        key.set_value("ProxyEnable", &1u32).map_err(|e| e.to_string())?;
        key.set_value("ProxyServer", &format!("127.0.0.1:{port}"))
            .map_err(|e| e.to_string())?;
        key.set_value("ProxyOverride", &"<local>").map_err(|e| e.to_string())?;
        refresh();
        Ok(())
    }

    pub fn clear_proxy() {
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, winreg::enums::KEY_SET_VALUE) {
            let _ = hkcu.set_value("ProxyEnable", &0u32);
        }
        refresh();
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn set_proxy(_port: u16) -> Result<(), String> {
        Ok(())
    }
    pub fn clear_proxy() {}
}

pub use imp::{clear_proxy, set_proxy};

#[cfg(target_os = "android")]
pub fn os_label() -> String {
    crate::app::crash::os_version()
}

#[cfg(target_os = "ios")]
pub fn os_label() -> String {
    crate::app::crash::os_version()
}

#[cfg(target_arch = "wasm32")]
pub fn os_label() -> String {
    "web".into()
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
pub fn os_label() -> String {
    "desktop".into()
}

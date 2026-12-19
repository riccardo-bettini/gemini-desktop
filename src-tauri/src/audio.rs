use std::collections::HashSet;

use crate::commands::{AudioDeviceInfo, AudioDevicesCache};

#[cfg(windows)]
pub fn enumerate_windows_audio_devices() -> AudioDevicesCache {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::Media::Audio::{
        eCapture, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };

    unsafe fn list_endpoints(enumerator: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<AudioDeviceInfo> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();

        let Ok(collection) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let Ok(count) = collection.GetCount() else {
            return out;
        };

        for idx in 0..count {
            let Ok(device) = collection.Item(idx) else {
                continue;
            };
            let id = match device.GetId() {
                Ok(pwstr) => {
                    let s = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    s
                }
                Err(_) => continue,
            };
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }

            let mut label = String::new();
            if let Ok(store) = device.OpenPropertyStore(STGM_READ) {
                if let Ok(mut prop) = store.GetValue(&PKEY_Device_FriendlyName) {
                    if let Ok(pwstr) = PropVariantToStringAlloc(&prop) {
                        label = pwstr.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pwstr.0 as *const _));
                    }
                    let _ = PropVariantClear(&mut prop);
                }
            }

            if label.trim().is_empty() {
                label = if flow == eCapture {
                    format!("Microfono {}", out.len() + 1)
                } else {
                    format!("Altoparlante {}", out.len() + 1)
                };
            }

            out.push(AudioDeviceInfo { id, label });
        }

        out.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
        out
    }

    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            return AudioDevicesCache::default();
        }

        let cache = match CoCreateInstance::<_, IMMDeviceEnumerator>(
            &MMDeviceEnumerator,
            None,
            CLSCTX_ALL,
        ) {
            Ok(enumerator) => AudioDevicesCache {
                inputs: list_endpoints(&enumerator, eCapture),
                outputs: list_endpoints(&enumerator, eRender),
            },
            Err(_) => AudioDevicesCache::default(),
        };

        if should_uninit {
            CoUninitialize();
        }

        cache
    }
}

#[cfg(not(windows))]
pub fn enumerate_windows_audio_devices() -> AudioDevicesCache {
    AudioDevicesCache::default()
}

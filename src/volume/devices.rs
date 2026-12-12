//! Панель устройств и строгая регулировка громкости выбранного источника.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub level: Option<f32>,
    pub outputs: Vec<Device>,
    pub inputs: Vec<Device>,
}

#[cfg(windows)]
mod imp {
    use super::{Device, Panel};
    use crate::volume::music_source_matches;
    use std::ptr;
    use windows::core::{Interface, GUID, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, AudioSessionStateActive, IAudioSessionControl2,
        IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToString, PROPVARIANT,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

    const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    #[repr(C)]
    pub struct PolicyConfigVtbl {
        base: windows::core::IUnknown_Vtbl,
        get_mix_format: usize,
        get_device_format: usize,
        reset_device_format: usize,
        set_device_format: usize,
        get_processing_period: usize,
        set_processing_period: usize,
        get_share_mode: usize,
        set_share_mode: usize,
        get_properties: usize,
        set_properties: usize,
        set_default_endpoint: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            PCWSTR,
            i32,
        ) -> windows::core::HRESULT,
    }

    // Запрашиваем именно IPolicyConfig. Таблица IUnknown не содержит SetDefaultEndpoint.
    #[repr(transparent)]
    #[derive(Clone)]
    struct PolicyConfig(windows::core::IUnknown);

    // По контракту IPolicyConfig, после IUnknown идут десять методов до SetDefaultEndpoint.
    unsafe impl Interface for PolicyConfig {
        type Vtable = PolicyConfigVtbl;
        const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    }

    impl PolicyConfig {
        unsafe fn set_default(&self, id: &str) -> windows::core::Result<()> {
            let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            (self.vtable().set_default_endpoint)(self.as_raw(), PCWSTR(wide.as_ptr()), eConsole.0)
                .ok()
        }
    }

    #[cfg(test)]
    #[test]
    #[ignore = "Требуется пользовательская сессия Windows со службой звука"]
    fn read_endpoints_and_query_policy_without_changing_devices() {
        let p = panel(None).unwrap();
        println!("outputs={} inputs={}", p.outputs.len(), p.inputs.len());
        assert!(p
            .outputs
            .iter()
            .chain(&p.inputs)
            .all(|d| !d.name.is_empty() && !d.id.is_empty()));
        unsafe {
            let _com = Com::init().unwrap();
            let _: PolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL).unwrap();
        }
    }

    struct Com;
    impl Com {
        unsafe fn init() -> windows::core::Result<Self> {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            Ok(Self)
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    fn err(context: &str, e: impl std::fmt::Display) -> String {
        format!("{context}: {e}")
    }

    unsafe fn take_wide(value: PWSTR) -> String {
        if value.0.is_null() {
            return String::new();
        }
        let mut len = 0;
        while *value.0.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(value.0, len))
    }

    unsafe fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }

    unsafe fn device_name(device: &IMMDevice) -> windows::core::Result<String> {
        let store: IPropertyStore = device.OpenPropertyStore(STGM_READ)?;
        let mut value: PROPVARIANT = store.GetValue(&FRIENDLY_NAME)?;
        let mut buffer = [0u16; 512];
        let converted = PropVariantToString(&value, &mut buffer);
        let _ = PropVariantClear(&mut value);
        converted?;
        Ok(String::from_utf16_lossy(
            &buffer[..buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len())],
        ))
    }

    unsafe fn devices(
        enumerator: &IMMDeviceEnumerator,
        flow: windows::Win32::Media::Audio::EDataFlow,
    ) -> windows::core::Result<Vec<Device>> {
        let current = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| d.GetId().ok())
            .map(|p| {
                let id = take_wide(p);
                CoTaskMemFree(Some(p.0.cast()));
                id
            });
        let collection = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut result = Vec::new();
        for index in 0..collection.GetCount()? {
            let device = collection.Item(index)?;
            let id = device.GetId()?;
            let id_text = take_wide(id);
            let selected = current.as_deref() == Some(id_text.as_str());
            CoTaskMemFree(Some(id.0.cast()));
            let name = device_name(&device).unwrap_or_else(|_| format!("Устройство {}", index + 1));
            result.push(Device {
                id: id_text,
                name,
                selected,
            });
        }
        Ok(result)
    }

    fn exe_name(pid: u32) -> String {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let result = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            if result.is_err() {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..len as usize])
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or_default()
                .into()
        }
    }

    unsafe fn player_sessions(
        enumerator: &IMMDeviceEnumerator,
        source: &str,
    ) -> Result<Vec<(u32, ISimpleAudioVolume)>, String> {
        let collection = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(|e| err("устройства вывода", e))?;
        let mut targets = Vec::new();
        for d in 0..collection.GetCount().map_err(|e| err("сессии звука", e))? {
            let device = collection
                .Item(d)
                .map_err(|e| err("устройство вывода", e))?;
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                continue;
            };
            for i in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(i) else {
                    continue;
                };
                let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = control.GetProcessId() else {
                    continue;
                };
                if pid == 0 || !music_source_matches(source, &exe_name(pid)) {
                    continue;
                }
                if control.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                if let Ok(volume) = session.cast::<ISimpleAudioVolume>() {
                    targets.push((pid, volume));
                }
            }
        }
        Ok(targets)
    }

    pub(super) fn panel(source: Option<String>) -> Result<Panel, String> {
        unsafe {
            let _com = Com::init().map_err(|e| err("COM", e))?;
            let enumerator = enumerator().map_err(|e| err("аудиоустройства", e))?;
            let outputs = devices(&enumerator, eRender).map_err(|e| err("устройства вывода", e))?;
            let inputs = devices(&enumerator, eCapture).map_err(|e| err("устройства ввода", e))?;
            let level = if let Some(source) = source.filter(|s| !s.trim().is_empty()) {
                let matches = player_sessions(&enumerator, &source)?;
                let mut pids = matches.iter().map(|(pid, _)| *pid);
                let unique = pids
                    .next()
                    .is_some_and(|first| pids.all(|pid| pid == first));
                if unique {
                    matches
                        .first()
                        .map(|(_, volume)| {
                            volume
                                .GetMasterVolume()
                                .map_err(|e| err("громкость источника", e))
                        })
                        .transpose()?
                } else {
                    None
                }
            } else {
                None
            };
            Ok(Panel {
                level,
                outputs,
                inputs,
            })
        }
    }

    pub(super) fn select_device(id: &str) -> Result<(), String> {
        if id.is_empty() || id.contains('\0') {
            return Err("некорректный ID устройства".into());
        }
        unsafe {
            let _com = Com::init().map_err(|e| err("COM", e))?;
            let enumerator = enumerator().map_err(|e| err("аудиоустройства", e))?;
            let mut found = false;
            for flow in [eRender, eCapture] {
                let collection = enumerator
                    .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
                    .map_err(|e| err("аудиоустройства", e))?;
                for i in 0..collection
                    .GetCount()
                    .map_err(|e| err("аудиоустройства", e))?
                {
                    if collection.Item(i).and_then(|d| d.GetId()).is_ok_and(|p| {
                        let equal = take_wide(p) == id;
                        CoTaskMemFree(Some(p.0.cast()));
                        equal
                    }) {
                        found = true;
                        break;
                    }
                }
                if found {
                    break;
                }
            }
            if !found {
                return Err("устройство не найдено или неактивно".into());
            }
            let policy: PolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)
                .map_err(|e| err("Windows Audio Policy", e))?;
            policy
                .set_default(id)
                .map_err(|e| err("смена устройства Windows", e))
        }
    }

    pub(super) fn set_player(source: String, level: f32) -> Result<(), String> {
        if !level.is_finite() || !(0.0..=1.0).contains(&level) {
            return Err("уровень должен быть в диапазоне 0..1".into());
        }
        if source.trim().is_empty() {
            return Err("источник не указан".into());
        }
        unsafe {
            let _com = Com::init().map_err(|e| err("COM", e))?;
            let enumerator = enumerator().map_err(|e| err("аудиоустройства", e))?;
            let collection = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .map_err(|e| err("устройства вывода", e))?;
            let mut targets = Vec::new();
            for d in 0..collection.GetCount().map_err(|e| err("сессии звука", e))? {
                let device = collection
                    .Item(d)
                    .map_err(|e| err("устройство вывода", e))?;
                let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    continue;
                };
                let Ok(sessions) = manager.GetSessionEnumerator() else {
                    continue;
                };
                for i in 0..sessions.GetCount().unwrap_or(0) {
                    let Ok(session) = sessions.GetSession(i) else {
                        continue;
                    };
                    let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    let Ok(pid) = control.GetProcessId() else {
                        continue;
                    };
                    if pid == 0 || !music_source_matches(&source, &exe_name(pid)) {
                        continue;
                    }
                    if control.GetState().ok() != Some(AudioSessionStateActive) {
                        continue;
                    }
                    if let Ok(volume) = session.cast::<ISimpleAudioVolume>() {
                        targets.push((pid, volume));
                    }
                }
            }
            let mut pids = targets.iter().map(|(pid, _)| *pid);
            let Some(first_pid) = pids.next() else {
                return Err(format!("активная сессия источника «{source}» не найдена"));
            };
            if !pids.all(|pid| pid == first_pid) {
                return Err(format!(
                    "источник «{source}» неоднозначен: найдено несколько процессов"
                ));
            }
            for (_, target) in targets {
                target
                    .SetMasterVolume(level, ptr::null())
                    .map_err(|e| err("громкость источника", e))?;
            }
            Ok(())
        }
    }
}

#[cfg(windows)]
pub fn panel(source: Option<String>) -> Result<Panel, String> {
    imp::panel(source)
}
#[cfg(windows)]
pub fn select_device(id: &str) -> Result<(), String> {
    imp::select_device(id)
}
#[cfg(windows)]
pub fn set_player(source: String, level: f32) -> Result<(), String> {
    imp::set_player(source, level)
}

#[cfg(not(windows))]
pub fn panel(_: Option<String>) -> Result<Panel, String> {
    Err("панель звука доступна только в Windows".into())
}
#[cfg(not(windows))]
pub fn select_device(_: &str) -> Result<(), String> {
    Err("устройства Windows доступны только в Windows".into())
}
#[cfg(not(windows))]
pub fn set_player(_: String, _: f32) -> Result<(), String> {
    Err("громкость источника доступна только в Windows".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn source_matching_is_strict_for_player_control() {
        assert!(crate::volume::music_source_matches("Chrome", "chrome.exe"));
        assert!(!crate::volume::music_source_matches("Chrome", "msedge.exe"));
        assert!(!crate::volume::music_source_matches(
            "Chrome",
            "chrome-helper.exe"
        ));
    }
}

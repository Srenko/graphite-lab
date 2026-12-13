use anyhow::{ensure, Result};
use serde::Serialize;
use std::ptr::null;
use windows::core::{w, Owned, GUID};
use windows::Win32::{
    Devices::{
        DeviceAndDriverInstallation::{
            CM_Get_DevNode_PropertyW, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
            SetupDiGetDeviceInstanceIdW, CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT,
            SP_DEVINFO_DATA,
        },
        Properties::{
            DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName, DEVPROPTYPE, DEVPROP_TYPE_GUID,
        },
    },
    Foundation::RPC_E_CHANGED_MODE,
    Media::Audio::{
        eCapture, eRender, EDataFlow, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, StructuredStorage::PropVariantToGUID,
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, STGM_READ,
    },
    UI::Shell::PropertiesSystem::PROPERTYKEY,
};

// The inbox USB Audio driver may expose a generic or localised endpoint name.
// The receiver's audio interface and its Core Audio endpoints share a container.
fn receiver_container() -> Result<Option<GUID>> {
    let usb = unsafe {
        Owned::new(SetupDiGetClassDevsW(
            None,
            w!("USB"),
            None,
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        )?)
    };
    let mut container = None;
    for index in 0.. {
        let mut info = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(*usb, index, &mut info) }.is_err() {
            break;
        }
        let mut id = [0; 512];
        if unsafe { SetupDiGetDeviceInstanceIdW(*usb, &info, Some(&mut id), None) }.is_err() {
            continue;
        }
        if !String::from_utf16_lossy(&id)
            .to_ascii_uppercase()
            .starts_with("USB\\VID_4C4A&PID_4155&MI_01\\")
        {
            continue;
        }
        let mut guid = GUID::zeroed();
        let mut kind = DEVPROPTYPE::default();
        let mut size = size_of::<GUID>() as u32;
        let status = unsafe {
            CM_Get_DevNode_PropertyW(
                info.DevInst,
                &DEVPKEY_Device_ContainerId,
                &mut kind,
                Some(std::ptr::addr_of_mut!(guid).cast()),
                &mut size,
                0,
            )
        };
        if status == CR_SUCCESS
            && kind == DEVPROP_TYPE_GUID
            && size == size_of::<GUID>() as u32
            && guid != GUID::zeroed()
            && guid != GUID::from_u128(u128::MAX)
        {
            ensure!(container.is_none(), "Найдено несколько приёмников Graphite");
            container = Some(guid);
        }
    }
    Ok(container)
}

fn matches_receiver(target: Option<GUID>, container: Option<GUID>, name: &str) -> bool {
    match (target, container) {
        (Some(expected), Some(found)) => found == expected,
        _ => name
            .to_ascii_lowercase()
            .contains("graphite 2 pro wireless"),
    }
}

pub struct Apartment(bool);

impl Apartment {
    pub fn enter() -> Result<Self> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr == RPC_E_CHANGED_MODE {
            return Ok(Self(false));
        }
        hr.ok()?;
        Ok(Self(true))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Serialize)]
pub struct Endpoint {
    name: String,
    pub volume: f32,
    pub muted: bool,
    #[serde(skip)]
    control: IAudioEndpointVolume,
}

impl Endpoint {
    fn find(
        devices: &IMMDeviceEnumerator,
        flow: EDataFlow,
        target: Option<GUID>,
    ) -> Result<Option<Self>> {
        let key = PROPERTYKEY {
            fmtid: DEVPKEY_Device_FriendlyName.fmtid,
            pid: DEVPKEY_Device_FriendlyName.pid,
        };
        let container_key = PROPERTYKEY {
            fmtid: DEVPKEY_Device_ContainerId.fmtid,
            pid: DEVPKEY_Device_ContainerId.pid,
        };
        let list = unsafe { devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)? };
        let mut endpoint = None;
        for index in 0..unsafe { list.GetCount()? } {
            let device = unsafe { list.Item(index)? };
            let Ok(store) = (unsafe { device.OpenPropertyStore(STGM_READ) }) else {
                continue;
            };
            let name = unsafe { store.GetValue(&key) }
                .map(|s| s.to_string())
                .unwrap_or_default();
            let container = unsafe {
                store
                    .GetValue(&container_key)
                    .and_then(|v| PropVariantToGUID(&v))
                    .ok()
            }
            .filter(|g| *g != GUID::zeroed() && *g != GUID::from_u128(u128::MAX));
            if !matches_receiver(target, container, &name) {
                continue;
            }
            #[cfg(test)]
            println!(
                "Graphite endpoint matched by USB container: {}",
                target.is_some() && target == container
            );
            ensure!(
                endpoint.is_none(),
                "Найдено несколько аудиоустройств Graphite"
            );
            let control = unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)? };
            let mut item = Self {
                name,
                volume: 0.0,
                muted: false,
                control,
            };
            item.sync()?;
            endpoint = Some(item);
        }
        Ok(endpoint)
    }

    pub fn sync(&mut self) -> Result<()> {
        self.volume =
            (unsafe { self.control.GetMasterVolumeLevelScalar()? } * 10000.0).round() / 100.0;
        self.muted = unsafe { self.control.GetMute()? }.as_bool();
        Ok(())
    }

    pub fn set_volume(&mut self, level: u8) -> Result<()> {
        ensure!(level <= 100, "Громкость вне диапазона");
        unsafe {
            self.control
                .SetMasterVolumeLevelScalar(f32::from(level) / 100.0, null())?
        };
        self.sync()
    }

    pub fn toggle_mute(&mut self) -> Result<()> {
        let muted = unsafe { self.control.GetMute()? }.as_bool();
        unsafe { self.control.SetMute(!muted, null())? };
        self.sync()
    }
}

#[derive(Default, Serialize)]
pub struct Audio {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback: Option<Endpoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub microphone: Option<Endpoint>,
}

impl Audio {
    pub fn open() -> Result<Self> {
        let target = receiver_container()?;
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        Ok(Self {
            playback: Endpoint::find(&devices, eRender, target)?,
            microphone: Endpoint::find(&devices, eCapture, target)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_name_requires_the_right_physical_receiver() {
        let receiver = Some(GUID::from_u128(123));
        let different = Some(GUID::from_u128(999));
        assert!(matches_receiver(receiver, receiver, "USB Audio Device"));
        assert!(!matches_receiver(
            receiver,
            different,
            "Graphite 2 Pro Wireless"
        ));
        assert!(!matches_receiver(receiver, None, "USB Audio Device"));
        assert!(!matches_receiver(None, None, "Graphite 2 Pro (Wired Mode)"));
        assert!(matches_receiver(
            None,
            None,
            "Mic (Graphite 2 Pro Wireless)"
        ));
    }
}

use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::{mem::size_of, thread, time::Duration};
use windows::{
    core::{Owned, PCWSTR},
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
    },
};

use crate::status::now;

const PRODUCT: &str = "Graphite 2 Pro Wireless";
const VERSION: [u8; 12] = [0xaa, 1, 0, 0, 3, 9, 0xff, 0x25, 0x12, 4, 0x17, 8];
const POINTER: [u8; 9] = [0xaa, 3, 4, 0xc0, 0xf9, 0, 1, 0xf9, 0xf8];

#[derive(Clone, Copy)]
enum Channel {
    Effects,
    Battery,
}

struct Device(Owned<HANDLE>);

impl Device {
    fn open(channel: Channel) -> Result<Self> {
        let (collection, access) = match channel {
            Channel::Effects => ("col01", GENERIC_READ.0 | GENERIC_WRITE.0),
            Channel::Battery => ("col02", 0),
        };
        let filter = format!("vid_4c4a&pid_4155&mi_00&{collection}#");
        let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        let mut len = 0;
        // The Configuration Manager API supplies a double-NUL-terminated UTF-16 list.
        let guid = unsafe { HidD_GetHidGuid() };
        ensure!(
            unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &guid, PCWSTR::null(), flags) }
                == CR_SUCCESS,
            "Список HID недоступен"
        );
        let mut list = vec![0u16; len as usize];
        ensure!(
            unsafe { CM_Get_Device_Interface_ListW(&guid, PCWSTR::null(), &mut list, flags) }
                == CR_SUCCESS,
            "Изменилось подключение USB"
        );
        let mut paths = list.split(|&v| v == 0).filter(|path| {
            String::from_utf16_lossy(path)
                .to_ascii_lowercase()
                .contains(&filter)
        });
        let path = paths.next().context("Приёмник не найден")?;
        ensure!(paths.next().is_none(), "Найдено несколько приёмников");
        let mut wide = path.to_vec();
        wide.push(0);
        // Keep the handle owned throughout identification and all subsequent requests.
        let handle = unsafe {
            Owned::new(CreateFileW(
                PCWSTR(wide.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )?)
        };
        let device = Self(handle);
        device.identify(channel)?;
        Ok(device)
    }

    fn identify(&self, channel: Channel) -> Result<()> {
        let mut attr = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let mut name = [0u16; 128];
        let mut data = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        let mut value = HIDP_VALUE_CAPS::default();
        let mut count = 1;
        // The preparsed data belongs to HID.dll; free it even if capability parsing fails.
        unsafe {
            ensure!(
                HidD_GetAttributes(*self.0, &mut attr).as_bool()
                    && (attr.VendorID, attr.ProductID) == (0x4c4a, 0x4155),
                "Неизвестный приёмник"
            );
            ensure!(
                HidD_GetProductString(*self.0, name.as_mut_ptr().cast(), size_of_val(&name) as u32)
                    .as_bool()
                    && String::from_utf16_lossy(name.split(|&v| v == 0).next().unwrap_or_default())
                        == PRODUCT,
                "Другая модель гарнитуры"
            );
            ensure!(
                HidD_GetPreparsedData(*self.0, &mut data).as_bool(),
                "Нет описания HID"
            );
            let parsed = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS
                && HidP_GetValueCaps(HidP_Feature, &mut value, &mut count, data)
                    == HIDP_STATUS_SUCCESS;
            let _ = HidD_FreePreparsedData(data);
            ensure!(parsed && count == 1, "Неожиданный формат HID");
        }
        let profile = (
            caps.UsagePage,
            caps.Usage,
            caps.FeatureReportByteLength,
            value.ReportID,
        );
        match channel {
            Channel::Battery => ensure!(
                attr.VersionNumber == 0x12 && profile == (0xff22, 1, 64, 0xaa),
                "Другая ревизия радиоприёмника"
            ),
            Channel::Effects => ensure!(
                profile == (0x0c, 1, 16, 0xed),
                "Другая версия управления эффектами"
            ),
        }
        Ok(())
    }

    fn get<const N: usize>(&self, id: u8) -> Result<[u8; N]> {
        let mut reply = [0; N];
        reply[0] = id;
        ensure!(
            unsafe { HidD_GetFeature(*self.0, reply.as_mut_ptr().cast(), N as u32) }.as_bool(),
            "Устройство не ответило"
        );
        ensure!(reply[0] == id, "Неверный ответ по USB");
        Ok(reply)
    }

    fn set<const N: usize>(&self, frame: &[u8; N]) -> Result<()> {
        ensure!(
            unsafe { HidD_SetFeature(*self.0, frame.as_ptr().cast(), N as u32) }.as_bool(),
            "Ошибка отправки запроса"
        );
        Ok(())
    }

    fn query(&self, selector: u8) -> Result<[u8; 16]> {
        ensure!(matches!(selector, 0..=14), "Неизвестный эффект");
        let mut packet = [0u8; 16];
        packet[..2].copy_from_slice(&[0xed, selector]);
        let length = if selector == 0 { 16 } else { 2 };
        ensure!(
            unsafe { HidD_SetOutputReport(*self.0, packet.as_ptr().cast(), length) }.as_bool(),
            "Не удалось запросить эффект"
        );
        let reply = self.get::<16>(0xed)?;
        ensure!(
            reply[1] <= 14 && (selector == 0 || (reply[1] >= 1 && reply[2] == selector)),
            "Неверный ответ на запрос эффекта"
        );
        Ok(reply)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Surround = 2,
    NoiseReduction = 14,
}

impl Effect {
    fn length(self) -> u8 {
        match self {
            Self::Surround => 4,
            Self::NoiseReduction => 3,
        }
    }
}

fn effect_packet(effect: Effect, enabled: bool, previous: &[u8; 16]) -> Result<[u8; 16]> {
    ensure!(
        previous[..3] == [0xed, effect.length(), effect as u8] && previous[3] <= 1,
        "Неподдерживаемый формат эффекта"
    );
    let end = 2 + effect.length() as usize;
    let mut packet = [0; 16];
    packet[..end].copy_from_slice(&previous[..end]);
    packet[3] = u8::from(enabled);
    Ok(packet)
}

pub fn set_effect(effect: Effect, enabled: bool) -> Result<()> {
    let device = Device::open(Channel::Effects)?;
    let support = device.query(0)?;
    let id = effect as u8;
    ensure!(
        support[2..2 + support[1] as usize].contains(&id),
        "Эффект недоступен"
    );
    let packet = effect_packet(effect, enabled, &device.query(id)?)?;
    device.set(&packet)?;
    let readback = device.query(id)?;
    let end = 2 + effect.length() as usize;
    ensure!(
        readback[..end] == packet[..end],
        "Приёмник не подтвердил изменение"
    );
    Ok(())
}

#[derive(Serialize, Default)]
pub struct Feature {
    pub id: u8,
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Receiver {
    timestamp: String,
    support_raw: String,
    supported_ids: Vec<u8>,
    features: Vec<Feature>,
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl Receiver {
    pub fn read() -> Result<Self> {
        let device = Device::open(Channel::Effects)?;
        let support = device.query(0)?;
        let supported_ids = support[2..2 + support[1] as usize].to_vec();
        let names = [
            "Unknown",
            "Equalizer",
            "Surround Headphone",
            "Audio Brilliant",
            "Dynamic Bass",
            "Smart Volume",
            "Voice Clarity",
            "Surround Max",
            "ENC",
            "Magic Voice",
            "Profile Control",
            "LED Control",
            "LED Mode",
            "Noise Reduction",
            "AI Noise Reduction",
        ];
        let mut features = Vec::new();
        for &id in &supported_ids {
            let name = names.get(id as usize).copied().unwrap_or("Unknown");
            let mut item = Feature {
                id,
                name,
                ..Default::default()
            };
            if name == "Unknown" {
                item.error = Some("Unknown feature; no request sent".into());
            } else {
                match device.query(id) {
                    Ok(raw) => {
                        item.raw = Some(hex(&raw));
                        item.values = Some(raw[3..2 + raw[1] as usize].to_vec());
                    }
                    Err(e) => item.error = Some(e.to_string()),
                }
            }
            features.push(item);
        }
        Ok(Self {
            timestamp: now(),
            support_raw: hex(&support),
            supported_ids,
            features,
        })
    }

    pub fn enabled(&self, effect: Effect) -> Option<bool> {
        let feature = self.features.iter().find(|f| f.id == effect as u8)?;
        let values = feature.values.as_ref()?;
        (values.len() + 1 == effect.length() as usize && values[0] <= 1).then(|| values[0] == 1)
    }
}

// Fixed queries for the verified 0309 build. The adjacent secondary-device
// fields contain defaults, so only the four primary power fields are requested.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    Version,
    Pointer,
    Power,
}

impl Request {
    fn frame(self) -> [u8; 64] {
        let prefix: &[u8] = match self {
            Self::Version => &[0xaa, 1, 0],
            Self::Pointer => &[0xaa, 3, 0, 1, 4, 1, 0, 0xf9, 0xf8],
            Self::Power => &[0xaa, 3, 0, 1, 16, 1, 0, 0xf9, 0xd0],
        };
        let mut frame = [0; 64];
        frame[..prefix.len()].copy_from_slice(prefix);
        frame
    }
}

fn read_power(mut query: impl FnMut(Request) -> Result<[u8; 64]>) -> Result<(u8, u32)> {
    ensure!(
        query(Request::Version)?.starts_with(&VERSION),
        "Другая версия прошивки"
    );
    ensure!(
        query(Request::Pointer)?.starts_with(&POINTER),
        "Структура питания не подтверждена"
    );
    let data = query(Request::Power)?;
    ensure!(data.starts_with(&[0xaa, 3, 16]), "Неверная длина ответа");
    let [cutoff, low, voltage, charge] = [3, 7, 11, 15]
        .map(|i| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]));
    if (cutoff, low) != (3_400_000, 3_600_000)
        || !(2_600_000..=4_550_000).contains(&voltage)
        || charge > 100
    {
        bail!("Неверные показания батареи");
    }
    Ok((charge as u8, voltage))
}

pub fn battery() -> Result<(u8, u32)> {
    let device = Device::open(Channel::Battery)?;
    read_power(|request| {
        device.set(&request.frame())?;
        thread::sleep(Duration::from_millis(300));
        device.get(0xaa)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(request: Request) -> [u8; 64] {
        let mut bytes = [0; 64];
        match request {
            Request::Version => bytes[..VERSION.len()].copy_from_slice(&VERSION),
            Request::Pointer => bytes[..POINTER.len()].copy_from_slice(&POINTER),
            Request::Power => {
                bytes[..3].copy_from_slice(&[0xaa, 3, 16]);
                for (field, val) in bytes[3..].as_chunks_mut::<4>().0.iter_mut().zip([
                    3_400_000u32,
                    3_600_000,
                    3_820_000,
                    43,
                    4_200_000,
                    100,
                ]) {
                    field.copy_from_slice(&val.to_le_bytes());
                }
            }
        }
        bytes
    }

    #[test]
    fn primary_fields_only() {
        let mut sent = Vec::new();
        let reading = read_power(|r| {
            sent.push(r);
            Ok(response(r))
        })
        .unwrap();
        assert_eq!(sent, [Request::Version, Request::Pointer, Request::Power]);
        assert_eq!(reading, (43, 3_820_000));
    }

    #[test]
    fn stop_at_unknown_firmware_or_structure() {
        for fail in [Request::Version, Request::Pointer] {
            let mut last = None;
            let reading = read_power(|request| {
                last = Some(request);
                let mut bytes = response(request);
                if request == fail {
                    bytes[5] ^= 1
                }
                Ok(bytes)
            });
            assert!(reading.is_err());
            assert_eq!(last, Some(fail));
        }
    }

    #[test]
    fn reject_invalid_power_data() {
        for (start, val) in [
            (2, 8u32),
            (3, 0),
            (7, 0),
            (11, 1234),
            (11, 5_000_000),
            (15, 101),
        ] {
            let reading = read_power(|request| {
                let mut bytes = response(request);
                if request == Request::Power {
                    bytes[start..start + 4].copy_from_slice(&val.to_le_bytes())
                }
                Ok(bytes)
            });
            assert!(reading.is_err());
        }
    }

    #[test]
    fn preserve_effect_parameters() {
        for effect in [Effect::Surround, Effect::NoiseReduction] {
            let mut old = [0; 16];
            old[..5].copy_from_slice(&[0xed, effect.length(), effect as u8, 0, 2]);
            let new = effect_packet(effect, true, &old).unwrap();
            assert_eq!(new[3], 1);
            assert_eq!(effect_packet(effect, false, &new).unwrap(), old);
            old[1] += 1;
            assert!(effect_packet(effect, true, &old).is_err());
        }
    }
}

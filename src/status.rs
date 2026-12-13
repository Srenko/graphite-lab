use crate::hid;
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use windows::{
    core::{Owned, GUID, PCWSTR},
    Win32::Devices::{DeviceAndDriverInstallation::*, Properties::*},
};

pub fn now() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

pub fn data_folder() -> PathBuf {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_owned));
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    // Installed copies keep user data out of the installation directory.
    // Portable builds keep the original behaviour without embedding a build path.
    if dir.join("unins000.dat").is_file() {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let data = PathBuf::from(local).join("Graphite Lab");
            if fs::create_dir_all(&data).is_ok() {
                return data;
            }
        }
    }
    dir
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes).context("Не удалось записать файл")?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e).context("Не удалось сохранить файл");
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Battery {
    Radio {
        percent: u8,
        voltage_uv: u32,
        firmware: String,
        source: String,
        read_at: String,
    },
    WindowsCached {
        percent: u8,
        name: String,
        source: String,
        connected: bool,
        read_at: String,
    },
    PhoneManual {
        percent: u8,
        source: String,
        observed_at: String,
        #[serde(default)]
        note: String,
    },
    #[default]
    Unavailable,
}

impl Battery {
    pub fn read(folder: &Path) -> Self {
        if let Ok((percent, voltage_uv)) = hid::battery() {
            return Self::Radio {
                percent,
                voltage_uv,
                firmware: "0309".into(),
                source: "graphite_ff22".into(),
                read_at: now(),
            };
        }
        windows_cache()
            .or_else(|| Self::phone(folder))
            .unwrap_or_default()
    }

    pub fn phone(folder: &Path) -> Option<Self> {
        let data = fs::read(folder.join("phone-battery.json")).ok()?;
        let reading: Self = serde_json::from_slice(&data).ok()?;
        match &reading {
            Self::PhoneManual {
                percent,
                observed_at,
                ..
            } if *percent <= 100 && DateTime::parse_from_rfc3339(observed_at).is_ok() => {
                Some(reading)
            }
            _ => None,
        }
    }

    pub fn save_phone(folder: &Path, percent: u8) -> Result<()> {
        ensure!(percent <= 100, "Введите целое число от 0 до 100");
        let reading = Self::PhoneManual {
            percent,
            observed_at: now(),
            source: "Android · вручную".into(),
            note: "Показание с телефона, введённое вручную.".into(),
        };
        write_json(&folder.join("phone-battery.json"), &reading)
    }
}

fn property(
    set: HDEVINFO,
    device: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
    expected: DEVPROPTYPE,
) -> Option<Vec<u8>> {
    let mut buf = [0; 2048];
    let mut kind = DEVPROPTYPE::default();
    let mut size = 0;
    unsafe {
        SetupDiGetDevicePropertyW(
            set,
            device,
            key,
            &mut kind,
            Some(&mut buf),
            Some(&mut size),
            0,
        )
        .ok()?;
    }
    (kind == expected).then(|| buf[..size as usize].to_vec())
}

fn windows_cache() -> Option<Battery> {
    let charge_key = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
        pid: 2,
    };
    let connection_key = DEVPROPKEY {
        fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
        pid: 15,
    };
    let devices = unsafe {
        Owned::new(
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
                .ok()?,
        )
    };
    let mut found = Vec::new();
    for index in 0.. {
        let mut info = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(*devices, index, &mut info) }.is_err() {
            break;
        }
        let mut id = [0; 512];
        if unsafe { SetupDiGetDeviceInstanceIdW(*devices, &info, Some(&mut id), None) }.is_err() {
            continue;
        }
        let id = String::from_utf16_lossy(&id).to_ascii_uppercase();
        if !(id.starts_with("BTH") || id.starts_with("SWD\\")) {
            continue;
        }
        let Some(level) = property(*devices, &info, &charge_key, DEVPROP_TYPE_BYTE) else {
            continue;
        };
        let Some(&percent) = level.first().filter(|&&v| v <= 100) else {
            continue;
        };
        let Some(raw) = property(
            *devices,
            &info,
            &DEVPKEY_Device_FriendlyName,
            DEVPROP_TYPE_STRING,
        )
        .or_else(|| {
            property(
                *devices,
                &info,
                &DEVPKEY_Device_DeviceDesc,
                DEVPROP_TYPE_STRING,
            )
        }) else {
            continue;
        };
        let utf16: Vec<_> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .take_while(|&v| v != 0)
            .collect();
        let name = String::from_utf16_lossy(&utf16);
        if !name.to_ascii_lowercase().contains("graphite") {
            continue;
        }
        let connected = property(*devices, &info, &connection_key, DEVPROP_TYPE_BOOLEAN)
            .is_some_and(|v| v.first().is_some_and(|&b| b != 0));
        found.push((connected, percent, name));
    }
    let (connected, percent, name) = found.iter().max_by_key(|r| r.0)?;
    if found.iter().any(|r| r.0 == *connected && r.1 != *percent) {
        return None;
    }
    Some(Battery::WindowsCached {
        percent: *percent,
        name: name.clone(),
        source: "windows_bluetooth".into(),
        connected: *connected,
        read_at: now(),
    })
}

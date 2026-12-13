# Graphite Lab

[Русский](README.md) · **English** · [Download for Windows x64](../../releases/latest)

Graphite Lab is an unofficial Windows app for the **io Graphite 2 Pro Wireless** headset. It controls audio through the 2.4 GHz USB receiver and shows the battery status reported by the headset. No Bluetooth adapter or phone is required. The app interface is in Russian.

![Graphite Lab with the headset, battery status and audio controls](docs/graphite-lab.png)

## Get started

1. Download `GraphiteLab-0.3.1-win-x64-Setup.exe` and `SHA256SUMS.txt` from [Releases](../../releases/latest). The installer is unsigned. To check the download, compare the output of `Get-FileHash .\GraphiteLab-0.3.1-win-x64-Setup.exe` with the published SHA-256.
2. Run the installer for your Windows account. Plug in the receiver, switch on the headset in 2.4 GHz mode and open Graphite Lab.
3. Adjust the two sliders for output and microphone levels. Click the speaker or microphone icon to mute or unmute it. The switches control surround sound and AI microphone noise reduction.

The app reads the receiver on launch and every 30 seconds. Click **Обновить** to refresh immediately. Click **Заряд** to see the source and time of the last reading.

## Install with the C-Media driver

The same release offers `GraphiteLab-0.3.1-win-x64-Driver-Import.exe` for Windows 11 x64. Run it as administrator and select your original `io_graphite_2_pro_wireless_audio_center_x64_Setup_1.0.8.exe` for this model. Setup downloads an open-source extractor, verifies the original file's SHA-256, and extracts the signed audio packages. Windows installs them alongside Graphite Lab. Internet access is required for extraction. Audio may briefly disconnect. Uninstalling Graphite Lab leaves the audio drivers installed.

## Compatibility and battery reporting

Tested on Windows 11 x64 with receiver `VID_4C4A&PID_4155`, USB revision `0012`, firmware `0309` and [Microsoft USB Audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes). Playback and microphone streams opened at 48 kHz. Volume, mute and both hardware effect switches passed readback tests. These checks do not measure acoustic quality.

The standard installer adds Graphite Lab and keeps existing drivers.

**Battery readings are experimental.** The app displays the values reported by the firmware. Voltage can stay unchanged for hours, and the time shown is when the app read the device. Accuracy at partial discharge still needs verification. The app skips the radio battery query if the firmware check fails. Cached Windows readings are labelled separately. Optional phone readings are kept as manual notes.

## Local data

Graphite Lab runs locally. The ⓘ menu lets you save a diagnostic report as `latest-state.json`. Manual readings go in `phone-battery.json`. Installed builds use `%LOCALAPPDATA%\Graphite Lab`. Portable builds write next to the executable. Review reports before posting them publicly.

## Build from source

Use Windows x64, stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows SDK. To build the installer, use Inno Setup 6.7.3 with Russian language support and `ISCC.exe` on PATH.

```powershell
cargo test --locked --release
cargo build --locked --release
ISCC.exe /FGraphiteLab-0.3.1-win-x64-Setup installer\GraphiteLab.iss
ISCC.exe /DImportDrivers /FGraphiteLab-0.3.1-win-x64-Driver-Import installer\GraphiteLab.iss
```

The portable binary is in `target\release`, and the installer is in `dist`. With a supported headset connected, run `cargo test --locked --release connected_device -- --ignored --nocapture` for a read-only hardware check. [GitHub Actions](.github/workflows/windows.yml) tests the code and builds the installer and checksum on Windows.

## License

Graphite Lab code is available under the [MIT License](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependencies and fonts. Product imagery and trademarks belong to their respective owners. This is an independent project with no affiliation to the manufacturer.

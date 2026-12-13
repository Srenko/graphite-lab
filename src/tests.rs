use super::*;
use anyhow::Result;

#[test]
#[ignore = "requires a Windows PC with the Graphite receiver"]
fn connected_device() -> Result<()> {
    let _apartment = audio::Apartment::enter()?;
    let receiver = hid::Receiver::read();
    let audio = audio::Audio::open();
    let battery = hid::battery();
    match &receiver {
        Ok(r) => println!("{}", serde_json::to_string_pretty(r)?),
        Err(e) => println!("Receiver error: {e:?}"),
    }
    match &audio {
        Ok(a) => println!("{}", serde_json::to_string_pretty(a)?),
        Err(e) => println!("Audio error: {e:?}"),
    }
    println!("Battery: {battery:?}");
    let receiver = receiver?;
    assert!(receiver.enabled(hid::Effect::Surround).is_some());
    assert!(receiver.enabled(hid::Effect::NoiseReduction).is_some());
    let audio = audio?;
    assert!(audio.playback.is_some() && audio.microphone.is_some());
    battery?;
    Ok(())
}

#[test]
fn manual_reading_roundtrip() -> Result<()> {
    let path = std::env::temp_dir().join(format!("gl-battery-test-{}", std::process::id()));
    std::fs::create_dir(&path)?;
    assert!(status::Battery::phone(&path).is_none());
    for percent in [0, 30, 100] {
        status::Battery::save_phone(&path, percent)?;
        assert!(
            matches!(status::Battery::phone(&path),Some(status::Battery::PhoneManual{percent:v,..}) if v == percent)
        );
    }
    assert!(status::Battery::save_phone(&path, 101).is_err());
    std::fs::remove_file(path.join("phone-battery.json"))?;
    std::fs::remove_dir(path)?;
    Ok(())
}

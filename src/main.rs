#![windows_subsystem = "windows"]

fn main() -> eframe::Result<()> {
    ui::run()
}

mod audio;
mod hid;
mod icons;
mod model;
mod status;
#[cfg(test)]
mod tests;
mod ui;

use crate::{
    audio::{Audio, Endpoint},
    hid::{self, Effect, Receiver},
    status::{self, Battery},
};
use anyhow::{anyhow, Context, Result};
use eframe::egui;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const PERIOD: Duration = Duration::from_secs(30);
const DEBOUNCE: Duration = Duration::from_millis(140);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Headphones,
    Mic,
}

impl Channel {
    pub fn effect(self) -> Effect {
        match self {
            Self::Headphones => Effect::Surround,
            Self::Mic => Effect::NoiseReduction,
        }
    }
}

#[derive(Default, Serialize)]
pub struct State {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receiver: Option<Receiver>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receiver_error: Option<String>,
    pub audio: Audio,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_error: Option<String>,
    pub battery: Battery,
}

impl State {
    fn read_receiver(&mut self) {
        let reading = Receiver::read();
        self.receiver_error = reading.as_ref().err().map(ToString::to_string);
        self.receiver = reading.ok();
    }
}

pub struct Model {
    pub state: State,
    pub folder: PathBuf,
    pub notice: Option<(String, Instant)>,
    pending: [Option<(u8, Instant)>; 2],
    refresh_at: Instant,
    worker: Option<mpsc::Receiver<Battery>>,
    save_report: bool,
}

impl Model {
    pub fn new() -> Self {
        Self {
            state: State::default(),
            folder: status::data_folder(),
            notice: None,
            pending: [None; 2],
            refresh_at: Instant::now(),
            worker: None,
            save_report: false,
        }
    }

    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }

    pub fn endpoint(&self, channel: Channel) -> Option<&Endpoint> {
        match channel {
            Channel::Headphones => self.state.audio.playback.as_ref(),
            Channel::Mic => self.state.audio.microphone.as_ref(),
        }
    }

    fn endpoint_mut(&mut self, channel: Channel) -> Result<&mut Endpoint> {
        match channel {
            Channel::Headphones => self.state.audio.playback.as_mut(),
            Channel::Mic => self.state.audio.microphone.as_mut(),
        }
        .context("Аудиоустройство недоступно")
    }

    pub fn volume(&self, channel: Channel) -> Option<u8> {
        let endpoint = self.endpoint(channel)?;
        Some(
            self.pending[channel as usize]
                .map(|v| v.0)
                .unwrap_or_else(|| endpoint.volume.round() as u8),
        )
    }

    pub fn adjust(&mut self, channel: Channel, value: u8, ctx: &egui::Context) {
        self.pending[channel as usize] = Some((value, Instant::now() + DEBOUNCE));
        ctx.request_repaint();
    }

    pub fn mute(&mut self, channel: Channel) {
        if let Err(e) = self.endpoint_mut(channel).and_then(Endpoint::toggle_mute) {
            self.notify(format!("Не удалось переключить звук. {e}"));
            self.refresh_at = Instant::now();
        }
    }

    pub fn effect(&mut self, channel: Channel, enabled: bool) {
        if let Err(e) = hid::set_effect(channel.effect(), enabled) {
            self.notify(format!("Не удалось переключить эффект. {e}"));
        }
        self.state.read_receiver();
    }

    pub fn notify(&mut self, message: String) {
        self.notice = Some((message, Instant::now() + Duration::from_secs(5)));
    }

    fn commit(&mut self, now: Instant) {
        for channel in [Channel::Headphones, Channel::Mic] {
            if let Some((value, due)) = self.pending[channel as usize] {
                if now >= due {
                    self.pending[channel as usize] = None;
                    if let Err(e) = self
                        .endpoint_mut(channel)
                        .and_then(|ep| ep.set_volume(value))
                    {
                        self.notify(format!("Не удалось изменить громкость. {e}"));
                        self.refresh_at = now;
                    }
                }
            }
        }
    }

    pub fn refresh(&mut self, ctx: &egui::Context, report: bool) {
        self.save_report |= report;
        if self.busy() {
            return;
        }
        self.state.read_receiver();
        let endpoints = Audio::open();
        self.state.audio_error = endpoints.as_ref().err().map(ToString::to_string);
        self.state.audio = endpoints.unwrap_or_default();
        let folder = self.folder.clone();
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let ctx = ctx.clone();
        ctx.request_repaint();
        // USB polling waits for three radio replies. Keep that work off the UI thread.
        std::thread::spawn(move || {
            let _ = tx.send(Battery::read(&folder));
            ctx.request_repaint();
        });
    }

    fn write_report(&self) -> Result<()> {
        status::write_json(&self.folder.join("latest-state.json"), &self.state)
            .map_err(|e| anyhow!("Ошибка сохранения отчёта. {e}"))
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.commit(now);
        if let Some(worker) = &self.worker {
            let response = match worker.try_recv() {
                Ok(battery) => Some(battery),
                Err(mpsc::TryRecvError::Disconnected) => Some(Battery::Unavailable),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(battery) = response {
                self.state.battery = battery;
                self.worker = None;
                self.refresh_at = now + PERIOD;
                if std::mem::take(&mut self.save_report) {
                    let message = match self.write_report() {
                        Ok(()) => "Отчёт сохранён в latest-state.json".into(),
                        Err(e) => e.to_string(),
                    };
                    self.notify(message);
                }
            }
        }
        if !self.busy() && now >= self.refresh_at && self.pending.iter().all(Option::is_none) {
            self.refresh(ctx, false);
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(32));
        } else if now < self.refresh_at {
            ctx.request_repaint_after(self.refresh_at - now);
        }
        for &(_, due) in self.pending.iter().flatten() {
            ctx.request_repaint_after(due.saturating_duration_since(now));
        }
        if let Some((_, until)) = &self.notice {
            if now >= *until {
                self.notice = None
            } else {
                ctx.request_repaint_after(*until - now)
            }
        }
    }
}

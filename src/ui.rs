use crate::{
    audio::Apartment,
    icons::{self, Icon},
    model::{Channel, Model},
    status::Battery,
};
use chrono::DateTime;
use eframe::egui::*;
use std::path::PathBuf;

const BACK: Color32 = Color32::from_rgb(243, 244, 246);
const INK: Color32 = Color32::from_rgb(28, 30, 36);
const MUTED: Color32 = Color32::from_rgb(105, 111, 122);
const ACCENT: Color32 = Color32::from_rgb(240, 60, 44);
const LINE: Color32 = Color32::from_rgb(232, 234, 238);
const TRACK: Color32 = Color32::from_rgb(225, 227, 232);
const GREEN: Color32 = Color32::from_rgb(24, 166, 107);
const WHITE: Color32 = Color32::WHITE;

pub fn run() -> eframe::Result<()> {
    let _apartment = Apartment::enter().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    let icon = image::load_from_memory(include_bytes!("../graphite.ico"))
        .expect("Graphite icon")
        .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Graphite Lab")
            .with_inner_size([1040., 660.])
            .with_min_inner_size([800., 510.])
            .with_decorations(false)
            .with_icon(IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Graphite Lab",
        options,
        Box::new(|cc| Ok(Box::new(Panel::new(&cc.egui_ctx)))),
    )
}

fn install_fonts(ctx: &Context) {
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = FontDefinitions::default();
    let regular = FontFamily::Proportional;
    for (name, file) in [
        ("normal", "segoeui.ttf"),
        ("medium", "seguisb.ttf"),
        ("bold", "segoeuib.ttf"),
    ] {
        let mut fallback = fonts.families[&regular].clone();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            fallback.insert(0, name.into());
        }
        let family = if name == "normal" {
            regular.clone()
        } else {
            FontFamily::Name(name.into())
        };
        fonts.families.insert(family, fallback);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    ctx.style_mut(|s| {
        s.visuals = Visuals::light();
        s.visuals.override_text_color = Some(INK);
        s.visuals.selection.bg_fill = ACCENT;
        s.visuals.selection.stroke = Stroke::new(1.0_f32, INK);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MUTED);
        s.spacing.item_spacing = vec2(8., 8.);
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles.insert(TextStyle::Button, medium(15.));
    });
}
fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn time(input: &str, format: &str) -> String {
    DateTime::parse_from_rfc3339(input)
        .map(|d| d.format(format).to_string())
        .unwrap_or_default()
}
fn volts(uv: u32) -> String {
    format!("{:.3} В", uv as f32 / 1_000_000.).replace('.', ",")
}

#[derive(PartialEq, Clone, Copy)]
enum Dialog {
    Battery,
    Info,
}

struct Panel {
    model: Model,
    picture: TextureHandle,
    refresh_started: Option<f64>,
    dialog: Option<Dialog>,
    phone: String,
    manual: Option<Battery>,
    error: String,
}

impl Panel {
    fn new(ctx: &Context) -> Self {
        install_fonts(ctx);
        let img = image::load_from_memory(include_bytes!("headset.png"))
            .expect("Headset asset")
            .into_rgba8();
        let pixels = ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        );
        let pic = ctx.load_texture(
            "Graphite 2 Pro Wireless",
            pixels,
            TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
        );
        Self {
            model: Model::new(),
            picture: pic,
            refresh_started: None,
            dialog: None,
            phone: String::new(),
            manual: None,
            error: String::new(),
        }
    }

    fn open(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.error.clear();
        self.phone.clear();
        self.manual = Battery::phone(&self.model.folder);
    }

    fn toolbar(&mut self, ui: &mut Ui, area: Rect, s: f32) {
        let painter = ui.painter().clone();
        painter.rect_filled(area, 0., WHITE);
        painter.hline(area.x_range(), area.bottom(), Stroke::new(1.0_f32, LINE));
        let y = area.center().y;
        let x = area.left() + 36. * s;
        icons::mark(&painter, pos2(x, y), 28. * s, ACCENT);
        let word = painter.text(
            pos2(x + 24. * s, y - 1. * s),
            Align2::LEFT_CENTER,
            "GRAPHITE",
            bold(19. * s),
            INK,
        );
        painter.text(
            pos2(word.right() + 5. * s, y - 1. * s),
            Align2::LEFT_CENTER,
            "LAB",
            bold(19. * s),
            ACCENT,
        );

        let maxed = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut right = area.right() - 5. * s;
        for (icon, label, action) in [
            (Icon::Cross, "Закрыть", ViewportCommand::Close),
            (
                if maxed { Icon::Restore } else { Icon::Maximize },
                if maxed {
                    "Восстановить"
                } else {
                    "Развернуть"
                },
                ViewportCommand::Maximized(!maxed),
            ),
            (Icon::Minimize, "Свернуть", ViewportCommand::Minimized(true)),
        ] {
            let center = pos2(right - 22. * s, y);
            let rect = Rect::from_center_size(center, Vec2::splat(38. * s));
            let btn = click(ui, rect, Id::new(label), label);
            let danger = matches!(icon, Icon::Cross) && btn.hovered();
            if danger {
                painter.rect_filled(rect, 9. * s, ACCENT);
            } else if btn.hovered() {
                painter.rect_filled(rect, 9. * s, BACK);
            }
            icons::draw(
                &painter,
                icon,
                center,
                17. * s,
                if danger { WHITE } else { INK },
            );
            if btn.clicked() {
                ui.ctx().send_viewport_cmd(action)
            }
            right -= 44. * s;
        }
        right -= 10. * s;
        painter.vline(
            right,
            y - 11. * s..=y + 11. * s,
            Stroke::new(1.0_f32, TRACK),
        );
        let info = pos2(right - 33. * s, y);
        let btn = click(
            ui,
            Rect::from_center_size(info, Vec2::splat(38. * s)),
            Id::new("info"),
            "О программе и диагностика",
        );
        icons::draw(
            &painter,
            Icon::Info,
            info,
            21. * s,
            if btn.hovered() { ACCENT } else { MUTED },
        );
        if btn.clicked() {
            self.open(Dialog::Info);
        }
        let r = Rect::from_center_size(pos2(right - 121. * s, y), vec2(118., 38.) * s);
        let btn = click(ui, r, Id::new("refresh"), "Обновить данные");
        let busy = self.model.busy();
        let col = if busy || btn.hovered() { ACCENT } else { MUTED };
        if btn.hovered() {
            painter.rect_filled(r, 10. * s, BACK);
        }
        // Start at the resting angle and finish the revolution even on a fast reply.
        let now = ui.input(|i| i.time);
        if busy {
            self.refresh_started.get_or_insert(now);
        }
        let angle = if let Some(start) = self.refresh_started {
            let turns = (now - start).max(0.);
            if turns >= 1. && !busy {
                self.refresh_started = None;
                0.
            } else {
                if turns >= 1. {
                    self.refresh_started = Some(start + turns.floor());
                }
                ui.ctx().request_repaint();
                (turns.fract() * 360.) as f32
            }
        } else {
            0.
        };
        icons::draw(
            &painter,
            Icon::Refresh(angle),
            pos2(r.left() + 19. * s, y),
            21. * s,
            col,
        );
        painter.text(
            pos2(r.left() + 36. * s, y - 1. * s),
            Align2::LEFT_CENTER,
            "Обновить",
            medium(15. * s),
            col,
        );
        if btn.clicked() {
            self.model.refresh(ui.ctx(), false);
        }

        let region = Rect::from_min_max(area.min, pos2(r.left(), area.bottom()));
        let drag = ui.interact(region, Id::new("titlebar"), Sense::click_and_drag());
        if drag.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!maxed))
        } else if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
        }
    }

    fn device(&mut self, ui: &mut Ui, area: Rect, s: f32) {
        let p = ui.painter().clone();
        card(&p, area, s);
        let state = &self.model.state;
        let live = matches!(state.battery, Battery::Radio { .. });
        let (msg, col) = if live {
            ("Подключено  ·  2,4 ГГц", GREEN)
        } else if self.model.busy() {
            ("Проверка связи…", MUTED)
        } else if state.receiver.is_some() {
            ("Приёмник подключён", MUTED)
        } else {
            ("Приёмник недоступен", MUTED)
        };
        let mid = area.center().x;
        p.text(
            pos2(mid, area.top() + 47. * s),
            Align2::CENTER_CENTER,
            "Graphite 2 Pro Wireless",
            bold(28. * s),
            INK,
        );
        let status = p.text(
            pos2(mid + 7. * s, area.top() + 81. * s),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(15. * s),
            MUTED,
        );
        p.circle_filled(
            pos2(status.left() - 12. * s, status.center().y + 1. * s),
            4. * s,
            col,
        );

        let footer = Rect::from_min_max(
            pos2(area.left() + 20. * s, area.bottom() - 88. * s),
            pos2(area.right() - 20. * s, area.bottom() - 10. * s),
        );
        let available = Rect::from_min_max(
            pos2(area.left() + 32. * s, area.top() + 101. * s),
            pos2(area.right() - 32. * s, footer.top() - 11. * s),
        );
        let dim = self.picture.size_vec2();
        let size = dim * (available.width() / dim.x).min(available.height() / dim.y);
        p.image(
            self.picture.id(),
            Rect::from_center_size(available.center(), size),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );

        let btn = click(ui, footer, Id::new("battery"), "Заряд и время измерения");
        if btn.hovered() {
            p.rect_filled(footer.shrink(5. * s), 12. * s, BACK);
        }
        let content = footer.shrink2(vec2(16. * s, 0.));
        p.hline(content.x_range(), footer.top(), Stroke::new(1.0_f32, LINE));
        let left = content.left();
        let right = content.right();
        let y = content.center().y;
        let (percent, label, caption) = match &state.battery {
            Battery::Radio {
                percent,
                voltage_uv,
                ..
            } => (Some(*percent), "Заряд", volts(*voltage_uv)),
            Battery::WindowsCached { percent, .. } => {
                (Some(*percent), "Кэш Windows", String::new())
            }
            _ => (None, "Заряд", String::new()),
        };
        let tint = match percent {
            None => MUTED,
            Some(0..=15) => ACCENT,
            _ if live => GREEN,
            _ => MUTED,
        };
        icons::battery(&p, pos2(left + 17. * s, y), s, percent, tint);
        p.text(
            pos2(left + 47. * s, y - 1. * s),
            Align2::LEFT_CENTER,
            label,
            medium(17. * s),
            INK,
        );
        icons::draw(
            &p,
            Icon::Arrow,
            pos2(right - 4. * s, y),
            16. * s,
            if btn.hovered() { ACCENT } else { MUTED },
        );
        let amount = percent.map_or_else(
            || {
                if self.model.busy() {
                    "…".into()
                } else {
                    "—".into()
                }
            },
            |v| format!("{v}%"),
        );
        let num = p.text(
            pos2(right - 29. * s, y - 2. * s),
            Align2::RIGHT_CENTER,
            amount,
            bold(27. * s),
            INK,
        );
        p.text(
            pos2(num.left() - 17. * s, y),
            Align2::RIGHT_CENTER,
            caption,
            FontId::proportional(15. * s),
            MUTED,
        );
        if btn.clicked() {
            self.open(Dialog::Battery)
        }
    }

    fn sound(&mut self, ui: &mut Ui, area: Rect, s: f32, channel: Channel) {
        let p = ui.painter().clone();
        card(&p, area, s);
        let (heading, icon, mute_icon, setting, symbol) = match channel {
            Channel::Headphones => (
                "Наушники",
                Icon::Headphones,
                Icon::Speaker,
                "Объёмный звук",
                Icon::Surround,
            ),
            Channel::Mic => (
                "Микрофон",
                Icon::Mic,
                Icon::Mic,
                "Шумоподавление AI",
                Icon::Wave,
            ),
        };
        let level = self.model.volume(channel);
        let muted = self.model.endpoint(channel).is_some_and(|e| e.muted);
        let ink = if level.is_none() { MUTED } else { INK };
        let inner = area.shrink2(vec2(32. * s, 0.));
        let x = inner.left();
        let right = inner.right();
        let at = |fraction: f32| area.top() + area.height() * fraction;
        let y = at(0.222);
        let icon_center = pos2(x + 21. * s, y);
        p.circle_filled(icon_center, 22. * s, BACK);
        icons::draw(&p, icon, icon_center, 24. * s, ink);
        p.text(
            pos2(x + 60. * s, y - 2. * s),
            Align2::LEFT_CENTER,
            heading,
            medium(23. * s),
            ink,
        );
        let amount = level.map_or_else(|| "—".to_owned(), |v| format!("{v}%"));
        p.text(
            pos2(right, y - 2. * s),
            Align2::RIGHT_CENTER,
            amount,
            bold(27. * s),
            if muted { MUTED } else { ink },
        );

        let y = at(0.488);
        let center = pos2(x + 21. * s, y);
        let box_rect = Rect::from_center_size(center, Vec2::splat(42. * s));
        let mut col = if muted { ACCENT } else { ink };
        if level.is_some() {
            let action = match (channel, muted) {
                (Channel::Headphones, false) => "Выключить звук",
                (Channel::Headphones, true) => "Включить звук",
                (Channel::Mic, false) => "Выключить микрофон",
                (Channel::Mic, true) => "Включить микрофон",
            };
            let btn = click(ui, box_rect, Id::new(("mute", channel)), action);
            if btn.hovered() {
                col = ACCENT
            }
            if btn.clicked() {
                self.model.mute(channel)
            }
        }
        icons::draw(&p, mute_icon, center, 22. * s, col);
        if muted {
            let pair = [center - vec2(9., 9.) * s, center + vec2(9., 9.) * s];
            p.line_segment(pair, Stroke::new(5. * s, WHITE));
            p.line_segment(pair, Stroke::new(2. * s, ACCENT));
        }
        let track = Rect::from_min_max(
            pos2(x + 61. * s, y - 3. * s),
            pos2(right - 8. * s, y + 3. * s),
        );
        let slider_id = Id::new(("level", channel));
        let mut thumb = 8.5 * s;
        let mut value = level.unwrap_or_default();
        if level.is_some() {
            let response = ui
                .interact(
                    track.expand2(vec2(11., 17.) * s),
                    slider_id,
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                WidgetInfo::slider(true, value as f64, format!("{heading}, громкость"))
            });
            if response.dragged() || response.clicked() || response.is_pointer_button_down_on() {
                response.request_focus();
                if let Some(pos) = response.interact_pointer_pos() {
                    value = (((pos.x - track.left()) / track.width()).clamp(0., 1.) * 100.).round()
                        as u8;
                }
            }
            if response.has_focus() {
                ui.input(|i| {
                    if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown) {
                        value = value.saturating_sub(1)
                    }
                    if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp) {
                        value = (value + 1).min(100)
                    }
                    if i.key_pressed(Key::Home) {
                        value = 0
                    }
                    if i.key_pressed(Key::End) {
                        value = 100
                    }
                });
            }
            if response.hovered() || response.has_focus() || response.dragged() {
                thumb = 10.5 * s;
            }
            if Some(value) != level {
                self.model.adjust(channel, value, ui.ctx())
            }
        }
        p.rect_filled(track, 4. * s, TRACK);
        if level.is_some() {
            let fill = if muted {
                Color32::from_gray(156)
            } else {
                ACCENT
            };
            let mut active = track;
            active.set_width(track.width() * value as f32 / 100.);
            let center = active.right_center();
            p.rect_filled(active, 4. * s, fill);
            p.circle_filled(center, thumb + 2. * s, WHITE);
            p.circle_filled(center, thumb, fill);
        }

        p.hline(inner.x_range(), at(0.68), Stroke::new(1.0_f32, LINE));
        let y = at(0.837);
        let enabled = self
            .model
            .state
            .receiver
            .as_ref()
            .and_then(|r| r.enabled(channel.effect()));
        icons::draw(&p, symbol, pos2(x + 21. * s, y), 22. * s, MUTED);
        p.text(
            pos2(x + 60. * s, y - 1. * s),
            Align2::LEFT_CENTER,
            setting,
            medium(17. * s),
            if enabled.is_some() { INK } else { MUTED },
        );
        let switch = Rect::from_center_size(pos2(right - 23. * s, y), vec2(46., 26.) * s);
        let id = Id::new(("effect", channel));
        let mut tint = Color32::from_rgb(201, 205, 212);
        if let Some(on) = enabled {
            let target =
                Rect::from_center_size(pos2(inner.center().x, y), vec2(inner.width(), 44. * s));
            let btn = ui
                .interact(target, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            btn.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, setting));
            if on {
                tint = ACCENT
            } else if btn.hovered() {
                tint = Color32::from_gray(163)
            }
            if btn.has_focus() {
                outline(ui, switch.expand(4. * s));
            }
            if btn.clicked() {
                self.model.effect(channel, !on)
            }
        } else {
            tint = LINE
        }
        let shift = ui
            .ctx()
            .animate_bool_with_time(id.with("knob"), enabled == Some(true), 0.15);
        p.rect_filled(switch, 13. * s, tint);
        p.circle_filled(
            pos2(switch.left() + (13. + 20. * shift) * s, y),
            10. * s,
            WHITE,
        );
    }

    fn details(&mut self, ui: &mut Ui) -> bool {
        let battery = &self.model.state.battery;
        let text=match battery {
            Battery::Radio{percent,voltage_uv,firmware,read_at,..}=>format!(
                "{percent}%  ·  {}  ·  {}\nПриёмник 2,4 ГГц, прошивка {firmware}.\nПоказания пока экспериментальные.",volts(*voltage_uv),time(read_at,"%d.%m, %H:%M:%S")),
            Battery::WindowsCached{percent,read_at,..}=>format!(
                "В кэше Windows сохранено {percent}%. Проверено в {}.\nДанные могут быть устаревшими.", time(read_at,"%H:%M")),
            _ if self.model.busy()=>"Проверяю связь с гарнитурой…".into(),
            _=>"Нет ответа по 2,4 ГГц. Проверьте питание гарнитуры и подключение приёмника.".into(),
        };
        ui.label(text);
        ui.add_space(7.);
        ui.separator();
        ui.add_space(6.);
        ui.label(RichText::new("Показание с телефона").font(medium(17.)));
        if let Some(Battery::PhoneManual {
            percent,
            observed_at,
            ..
        }) = &self.manual
        {
            ui.label(
                RichText::new(format!(
                    "Вручную  ·  {percent}%  ·  {}",
                    time(observed_at, "%d.%m.%Y, %H:%M")
                ))
                .color(MUTED),
            );
        }
        let save = ui
            .horizontal(|ui| {
                let input = Frame::new()
                    .fill(BACK)
                    .corner_radius(8)
                    .stroke(Stroke::new(1.0_f32, TRACK))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        let input = ui.add(
                            TextEdit::singleline(&mut self.phone)
                                .hint_text("0–100")
                                .frame(false)
                                .desired_width(65.),
                        );
                        ui.label(RichText::new("%").color(MUTED));
                        input
                    });
                if input.inner.has_focus() {
                    outline(ui, input.response.rect);
                }
                ui.add_space(6.);
                primary(ui, "Сохранить")
                    || (input.inner.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            })
            .inner;
        if save {
            let result = self
                .phone
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|v| *v <= 100)
                .ok_or_else(|| anyhow::anyhow!("Введите целое число от 0 до 100"))
                .and_then(|n| Battery::save_phone(&self.model.folder, n));
            match result {
                Ok(()) => {
                    self.model.notify("Показание с телефона сохранено".into());
                    if matches!(
                        self.model.state.battery,
                        Battery::PhoneManual { .. } | Battery::Unavailable
                    ) {
                        self.model.state.battery =
                            Battery::phone(&self.model.folder).unwrap_or_default();
                    }
                    return true;
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if !self.error.is_empty() {
            ui.label(RichText::new(&self.error).color(ACCENT));
        }
        false
    }

    fn modal(&mut self, ctx: &Context, dialog: Dialog) {
        let frame = Frame::new().fill(WHITE).corner_radius(18).inner_margin(26);
        let result = Modal::new(Id::new("modal"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(85))
            .show(ctx, |ui| {
                ui.set_width(385.);
                let title = if dialog == Dialog::Info {
                    "Graphite Lab"
                } else {
                    "Батарея"
                };
                let mut close = ui
                    .horizontal(|ui| {
                        ui.heading(RichText::new(title).font(bold(23.)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (rect, btn) =
                                ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                            icons::draw(
                                ui.painter(),
                                Icon::Cross,
                                rect.center(),
                                18.,
                                if btn.hovered() { ACCENT } else { MUTED },
                            );
                            btn.on_hover_cursor(CursorIcon::PointingHand).clicked()
                        })
                        .inner
                    })
                    .inner;
                ui.add_space(8.);
                if dialog == Dialog::Battery {
                    close |= self.details(ui)
                } else {
                    ui.label(format!(
                        "Версия {}  ·  Graphite 2 Pro Wireless",
                        env!("CARGO_PKG_VERSION")
                    ));
                    ui.label(
                        RichText::new(
                            "Данные обновляются каждые 30 секунд. Панель работает локально.",
                        )
                        .color(MUTED),
                    );
                    if let Some(msg) = &self.model.state.receiver_error {
                        ui.label(format!("Приёмник USB — {msg}"));
                    }
                    if let Some(msg) = &self.model.state.audio_error {
                        ui.label(format!("Звук Windows — {msg}"));
                    }
                    ui.add_space(6.);
                    ui.separator();
                    ui.add_space(6.);
                    ui.label(RichText::new("Диагностика").font(medium(17.)));
                    ui.label("Файл отчёта о звуке, приёмнике и батарее");
                    ui.label(
                        RichText::new(
                            self.model
                                .folder
                                .join("latest-state.json")
                                .display()
                                .to_string(),
                        )
                        .color(MUTED),
                    );
                    ui.add_space(4.);
                    if primary(ui, "Сохранить отчёт") {
                        self.model.refresh(ctx, true);
                        close = true;
                    }
                }
                close
            });
        if result.inner || result.should_close() {
            self.dialog = None
        }
    }
}

fn card(p: &Painter, r: Rect, s: f32) {
    p.rect_filled(
        r.translate(vec2(0., 2. * s)),
        18. * s,
        Color32::from_black_alpha(4),
    );
    p.rect_filled(r, 18. * s, WHITE);
    p.rect_stroke(r, 18. * s, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
}

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(RichText::new(label).color(WHITE))
            .fill(ACCENT)
            .min_size(vec2(146., 38.))
            .corner_radius(9),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn outline(ui: &Ui, r: Rect) {
    ui.painter()
        .rect_stroke(r, 9., Stroke::new(1.0_f32, ACCENT), StrokeKind::Inside);
}

fn click(ui: &mut Ui, area: Rect, id: Id, caption: &str) -> Response {
    let resp = ui
        .interact(area, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(caption);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, caption));
    if resp.has_focus() {
        outline(ui, area);
    }
    resp
}

fn resize(ui: &mut Ui, area: Rect) {
    use ResizeDirection::*;
    if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (direction, cur) = match (
        pos.x < area.left() + 5.,
        pos.x > area.right() - 5.,
        pos.y < area.top() + 5.,
        pos.y > area.bottom() - 5.,
    ) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (true, _, _, _) => (West, CursorIcon::ResizeHorizontal),
        (_, true, _, _) => (East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cur);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

impl eframe::App for Panel {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.model.tick(ctx);
        self.show(ctx);
    }
}

impl Panel {
    fn show(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::new().fill(BACK))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let scale = (bounds.width() / 1040.)
                    .min(bounds.height() / 660.)
                    .clamp(0.7, 1.35);
                let toolbar = Rect::from_min_size(bounds.min, vec2(bounds.width(), 66. * scale));
                self.toolbar(ui, toolbar, scale);
                let rest =
                    Rect::from_min_max(toolbar.left_bottom(), bounds.max).shrink(26. * scale);
                let content = Rect::from_center_size(
                    rest.center(),
                    rest.size().min(vec2(1170., 690.) * scale),
                );
                let gap = 20. * scale;
                let split = content.left() + (content.width() - gap) * 0.462;
                let mid = content.center().y;
                self.device(
                    ui,
                    Rect::from_min_max(content.min, pos2(split, content.bottom())),
                    scale,
                );
                self.sound(
                    ui,
                    Rect::from_min_max(
                        pos2(split + gap, content.top()),
                        pos2(content.right(), mid - gap / 2.),
                    ),
                    scale,
                    Channel::Headphones,
                );
                self.sound(
                    ui,
                    Rect::from_min_max(pos2(split + gap, mid + gap / 2.), content.max),
                    scale,
                    Channel::Mic,
                );
                if self.dialog.is_none() {
                    resize(ui, bounds);
                }
            });
        if let Some(dialog) = self.dialog {
            self.modal(ctx, dialog)
        }
        if let Some((text, _)) = &self.model.notice {
            Area::new(Id::new("notice"))
                .order(Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -16.))
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(INK)
                        .corner_radius(11)
                        .inner_margin(Margin::symmetric(20, 12))
                        .show(ui, |ui| {
                            ui.set_max_width(580.);
                            ui.label(RichText::new(text).color(WHITE));
                        });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogs_work_with_receiver_disconnected() {
        let ctx = Context::default();
        let mut panel = Panel::new(&ctx);
        let frame = |panel: &mut Panel, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040., 660.))),
                events,
                ..Default::default()
            };
            let _output = ctx.run(input, |ctx| panel.show(ctx));
        };
        let click = |panel: &mut Panel, pos| {
            for pressed in [true, false] {
                frame(
                    panel,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        frame(&mut panel, vec![]);
        for (point, dialog) in [
            (pos2(230., 580.), Dialog::Battery),
            (pos2(860., 33.), Dialog::Info),
        ] {
            click(&mut panel, point);
            assert!(panel.dialog == Some(dialog));
            frame(&mut panel, vec![]);
            frame(&mut panel, vec![]);
            click(&mut panel, pos2(60., 80.));
            assert!(panel.dialog.is_none());
            frame(&mut panel, vec![]);
            frame(&mut panel, vec![]);
        }
    }
}

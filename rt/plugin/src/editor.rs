//! The plug-in's window: the instrument by family, its presets, what the controller is doing, and the controls.
//! The pictures of the app (the horn, the mouthpiece, the string instrument) are not here yet.
use crate::{bank, Breath, HornParams, Meter, Played};
use nih_plug::prelude::*;
use nih_plug_egui::egui::{self, Color32};
use nih_plug_egui::{create_egui_editor, widgets::ParamSlider};
use openhorn_rt::bank::FAMILIES;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

pub const SIZE: (u32, u32) = (560, 640);
const ACCENT: Color32 = Color32::from_rgb(214, 158, 72);     // brass, as the app
const LABEL: f32 = 190.0;
const WIDE: f32 = 300.0;

/// What the window keeps between frames.
struct Seen {
    /// The level shown: jumps up with the sound, falls back slowly.
    level: f32,
}

fn style(ctx: &egui::Context) {
    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = egui::vec2(8.0, 5.0);
    st.spacing.slider_rail_height = 5.0;
    st.spacing.interact_size.y = 22.0;
    st.visuals = egui::Visuals::dark();
    st.visuals.selection.bg_fill = Color32::from_rgb(196, 222, 250);
    st.visuals.selection.stroke = egui::Stroke::new(1.0, Color32::from_gray(20));
    st.visuals.widgets.inactive.bg_fill = Color32::from_gray(52);
    st.visuals.panel_fill = Color32::from_gray(24);
    st.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    st.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    st.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
    ctx.set_style(st);
}

fn note_name(n: i32) -> String {
    const N: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
    format!("{}{}", N[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)
}

/// A label in a column of its own width, set to the left.
fn label(ui: &mut egui::Ui, width: f32, text: impl Into<egui::WidgetText>) {
    ui.allocate_ui_with_layout(egui::vec2(width, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.set_min_width(width); ui.label(text); });
}

fn group(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(title).color(ACCENT).strong());
}

fn set<P: Param>(setter: &ParamSetter, p: &P, v: P::Plain) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}

fn slider<P: Param>(ui: &mut egui::Ui, setter: &ParamSetter, label: &str, p: &P) {
    ui.horizontal(|ui| {
        self::label(ui, LABEL, label);
        ui.add(ParamSlider::for_param(p, setter).with_width(WIDE - 90.0));
    });
}

fn toggle(ui: &mut egui::Ui, setter: &ParamSetter, label: &str, p: &BoolParam) {
    let mut v = p.value();
    if ui.checkbox(&mut v, label).changed() { set(setter, p, v) }
}

/// A bar from `from` to `to` (both 0..1 of the width).
fn bar(ui: &mut egui::Ui, width: f32, from: f32, to: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 10.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(2), Color32::from_gray(48));
    let (a, b) = (from.min(to).clamp(0.0, 1.0), from.max(to).clamp(0.0, 1.0));
    if b > a {
        let r = egui::Rect::from_min_max(egui::pos2(rect.left() + a * rect.width(), rect.top()), egui::pos2(rect.left() + b * rect.width(), rect.bottom()));
        p.rect_filled(r, egui::CornerRadius::same(2), color);
    }
}

fn meter_row(ui: &mut egui::Ui, label: &str, text: String, from: f32, to: f32, color: Color32) {
    ui.horizontal(|ui| {
        self::label(ui, 60.0, egui::RichText::new(label).weak());
        bar(ui, 330.0, from, to, color);
        ui.label(egui::RichText::new(text).monospace());
    });
}

pub fn create(params: Arc<HornParams>, meter: Arc<Meter>) -> Option<Box<dyn Editor>> {
    create_egui_editor(params.editor.clone(), Seen { level: 0.0 }, |ctx, _| style(ctx), move |ctx, setter, seen| {
        let b = bank();
        let field = &params.voice_name.0;
        let voice = field.effective(params.voice.value());
        let (horn, _) = b.voices[voice];
        // a voice chosen here is meant as it is, whatever a saved project named
        let choose = |v: usize| { field.chosen(); set(setter, &params.voice, v as i32) };
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("OpenHorn");
                ui.label(egui::RichText::new(env!("CARGO_PKG_VERSION")).weak());
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                label(ui, LABEL - 100.0, "Instrument");
                egui::ComboBox::from_id_salt("instrument").width(WIDE).height(520.0).selected_text(b.horns[horn].name).show_ui(ui, |ui| {
                    for (family, ids) in FAMILIES {
                        ui.label(egui::RichText::new(family).color(ACCENT).small());
                        for id in ids {
                            let Some(h) = b.horns.iter().position(|h| h.id == *id) else { continue };
                            if ui.selectable_label(h == horn, format!("   {}", b.horns[h].name)).clicked() && h != horn {
                                if let Some(v) = b.voices.iter().position(|x| x.0 == h) { choose(v) }
                            }
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                label(ui, LABEL - 100.0, "Preset");
                let name = |v: usize| b.voices[v].1.map_or("Plain", |j| b.presets[j].name.as_str());
                egui::ComboBox::from_id_salt("preset").width(WIDE).height(520.0).selected_text(name(voice)).show_ui(ui, |ui| {
                    for v in (0..b.voices.len()).filter(|v| b.voices[*v].0 == horn) {
                        if ui.selectable_label(v == voice, name(v)).clicked() && v != voice { choose(v) }
                    }
                });
                if meter.voice.load(Relaxed) != voice as i32 { ui.spinner(); }
            });

            ui.add_space(6.0);
            let key = meter.key.load(Relaxed);
            let breath = f32::from_bits(meter.breath.load(Relaxed));
            let lip = f32::from_bits(meter.lip.load(Relaxed));
            let peak = f32::from_bits(meter.peak.swap(0, Relaxed));
            seen.level = peak.max(seen.level * 0.9);
            let db = 20.0 * seen.level.max(1e-6).log10();
            let shift = if params.written.value() { b.setup(voice).transpose } else { 0 } + params.transpose.value();
            meter_row(ui, "Note", if key < 0 { "–".into() } else { note_name(key + shift) }, 0.0, if key < 0 { 0.0 } else { (key + shift) as f32 / 127.0 }, Color32::from_gray(150));
            meter_row(ui, "Breath", format!("{:3.0}", breath * 127.0), 0.0, breath, ACCENT);
            meter_row(ui, "Lip", format!("{lip:+.2}"), 0.5, 0.5 + 0.5 * lip, Color32::from_rgb(120, 170, 220));
            meter_row(ui, "Level", if db < -59.0 { "–".into() } else { format!("{db:.0} dB") }, 0.0, (db + 48.0) / 48.0, if db > -1.0 { Color32::from_rgb(220, 90, 70) } else { Color32::from_rgb(110, 190, 120) });

            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                group(ui, "Sound");
                slider(ui, setter, "Volume", &params.volume);
                slider(ui, setter, "Room", &params.room);
                toggle(ui, setter, "Effects, EQ and room", &params.effects);

                group(ui, "Pitch");
                slider(ui, setter, "Transpose", &params.transpose);
                toggle(ui, setter, "Wind controller transposition (a tenor sounds a ninth below the key)", &params.written);
                toggle(ui, setter, "Fine tuning", &params.fine);

                group(ui, "Wind controller");
                ui.horizontal(|ui| {
                    label(ui, LABEL, "Played by");
                    let now = params.played_by.value().to_index();
                    egui::ComboBox::from_id_salt("played").width(WIDE - 90.0).selected_text(Played::variants()[now]).show_ui(ui, |ui| {
                        for (i, name) in Played::variants().iter().enumerate() {
                            if ui.selectable_label(i == now, *name).clicked() && i != now { set(setter, &params.played_by, Played::from_index(i)) }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    label(ui, LABEL, "Breath from");
                    let now = params.breath_from.value().to_index();
                    egui::ComboBox::from_id_salt("breath").width(WIDE - 90.0).selected_text(Breath::variants()[now]).show_ui(ui, |ui| {
                        for (i, name) in Breath::variants().iter().enumerate() {
                            if ui.selectable_label(i == now, *name).clicked() && i != now { set(setter, &params.breath_from, Breath::from_index(i)) }
                        }
                    });
                });
                slider(ui, setter, "Breath sensitivity", &params.breath_gain);
                toggle(ui, setter, "Pitch bend is the lip", &params.lip);
                slider(ui, setter, "Lip bend range", &params.bend_range);

                group(ui, "Embouchure");
                slider(ui, setter, "Blowing pressure", &params.emb_pressure);
                // a flute or a ney has a jet of air and no reed: one control, under its own name
                let kind = b.horns[horn].model.kind;
                if kind.jet() {
                    slider(ui, setter, "Jet travel", &params.emb_opening);
                } else {
                    slider(ui, setter, "Reed opening", &params.emb_opening);
                    slider(ui, setter, "Lip damping", &params.emb_damping);
                    slider(ui, setter, "Lip position", &params.emb_lip);
                }

                group(ui, "Keys, played without breath");
                slider(ui, setter, "Breath", &params.keys_breath);
                slider(ui, setter, "Vibrato", &params.keys_vibrato);
                slider(ui, setter, "One breath lasts", &params.keys_lung);
                ui.add_space(8.0);
            });
        });
    })
}

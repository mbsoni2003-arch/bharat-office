//! **Google Gemini AI Assistant** for Bharat Office.
//!
//! Provides a Copilot-style right-side drawer that calls the official Gemini REST API
//! (`generativelanguage.googleapis.com/v1beta/models/{model}:generateContent`) on a
//! background thread so the editor stays 60fps responsive.
//!
//! API key resolution order:
//! 1. Saved in-app key (`AppSettings.gemini_api_key` in `~/.config/bharat-office/settings.json`)
//! 2. `GEMINI_API_KEY` environment variable

use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use bharat_design::{Palette, accent_button, muted_caption, paint_card};
use egui::{Color32, CornerRadius, Rect, Stroke, Ui, Vec2};
use serde_json::{Value, json};

/// Supported Gemini models selectable inside the drawer.
pub const GEMINI_MODELS: &[(&str, &str)] = &[
    ("gemini-2.5-flash", "Gemini 2.5 Flash (Fast)"),
    ("gemini-2.5-pro", "Gemini 2.5 Pro (Deep)"),
    ("gemini-2.0-flash", "Gemini 2.0 Flash"),
];

#[derive(Clone, Debug)]
pub enum ChatRole {
    User,
    Gemini,
    Error,
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
}

/// Persistent UI + async request state for the Gemini sidebar.
pub struct GeminiState {
    pub open: bool,
    pub width: f32,
    pub show_settings: bool,
    pub prompt: String,
    pub include_doc_context: bool,
    pub messages: Vec<ChatMessage>,
    pub inflight: Option<Receiver<Result<String, String>>>,
    pub key_draft: String,
    pub key_synced: bool,
}

impl Default for GeminiState {
    fn default() -> Self {
        Self {
            open: false,
            width: 340.0,
            show_settings: false,
            prompt: String::new(),
            include_doc_context: true,
            messages: Vec::new(),
            inflight: None,
            key_draft: String::new(),
            key_synced: false,
        }
    }
}

/// Actions emitted by the Gemini sidebar back to `BharatApp`.
pub enum GeminiAction {
    InsertText(String),
    ReplaceSelection(String),
    CopyText(String),
    SaveSettings { api_key: String, model: String },
    Status(String),
}

/// Resolve the active Gemini API key (saved setting first, then `GEMINI_API_KEY` env var).
pub fn resolve_api_key(saved: &str) -> Option<(String, &'static str)> {
    let trimmed = saved.trim();
    if !trimmed.is_empty() {
        return Some((trimmed.to_string(), "settings"));
    }
    if let Ok(env_key) = std::env::var("GEMINI_API_KEY") {
        let t = env_key.trim();
        if !t.is_empty() {
            return Some((t.to_string(), "GEMINI_API_KEY"));
        }
    }
    None
}

impl GeminiState {
    /// Spawn a background HTTPS request to Gemini without blocking the UI thread.
    pub fn send_prompt(
        &mut self,
        ctx: &egui::Context,
        user_prompt: String,
        doc_text: &str,
        api_key: String,
        model: String,
    ) {
        let prompt = user_prompt.trim().to_string();
        if prompt.is_empty() || self.inflight.is_some() {
            return;
        }
        self.messages.push(ChatMessage {
            role: ChatRole::User,
            text: prompt.clone(),
        });

        let full_prompt = if self.include_doc_context && !doc_text.trim().is_empty() {
            // Keep document payload bounded so prompts stay snappy and within limits.
            let snippet: String = doc_text.chars().take(12_000).collect();
            format!(
                "You are Gemini inside Bharat Office (an Indian MS Office-style word processor). \
                 Respond concisely and cleanly with plain text ready to insert into the document.\n\n\
                 --- CURRENT DOCUMENT ---\n{snippet}\n--- END DOCUMENT ---\n\n\
                 USER REQUEST:\n{prompt}"
            )
        } else {
            format!(
                "You are Gemini inside Bharat Office (an Indian MS Office-style word processor). \
                 Respond concisely and cleanly with plain text ready to insert into the document.\n\n\
                 {prompt}"
            )
        };

        let (tx, rx) = mpsc::channel();
        self.inflight = Some(rx);
        let repaint_ctx = ctx.clone();

        thread::spawn(move || {
            let res = call_gemini_api(&api_key, &model, &full_prompt);
            let _ = tx.send(res);
            repaint_ctx.request_repaint();
        });
    }

    /// Poll background Gemini thread once per frame.
    pub fn poll(&mut self) -> Option<String> {
        let rx = self.inflight.as_ref()?;
        match rx.try_recv() {
            Ok(Ok(reply)) => {
                self.inflight = None;
                self.messages.push(ChatMessage {
                    role: ChatRole::Gemini,
                    text: reply,
                });
                Some("Gemini replied".into())
            }
            Ok(Err(err)) => {
                self.inflight = None;
                self.messages.push(ChatMessage {
                    role: ChatRole::Error,
                    text: err.clone(),
                });
                Some(format!("Gemini error: {err}"))
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.inflight = None;
                self.messages.push(ChatMessage {
                    role: ChatRole::Error,
                    text: "Request thread ended unexpectedly.".into(),
                });
                Some("Gemini request failed".into())
            }
        }
    }
}

fn call_gemini_api(api_key: &str, model: &str, prompt: &str) -> Result<String, String> {
    let model_id = if model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        model.trim()
    };
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model_id}:generateContent"
    );
    let body = json!({
        "contents": [{
            "role": "user",
            "parts": [{ "text": prompt }]
        }]
    });
    let payload = serde_json::to_vec(&body).map_err(|e| format!("Failed to serialize request: {e}"))?;

    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(45)))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);

    let mut resp = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("x-goog-api-key", api_key)
        .send(payload.as_slice())
        .map_err(|e| format!("Network error contacting Gemini: {e}"))?;

    let status = resp.status().as_u16();
    let raw = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Failed to read Gemini response: {e}"))?;

    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|_| format!("Gemini returned non-JSON response (HTTP {status})."))?;

    if status >= 400 {
        let msg = parsed
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("Unknown API error");
        return Err(format!("HTTP {status}: {msg}"));
    }

    let text = parsed
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();

    if text.trim().is_empty() {
        return Err("Gemini returned an empty response.".into());
    }
    Ok(text.trim().to_string())
}

/// Render the docked right-side Gemini AI Assistant drawer.
pub fn show_gemini_drawer(
    ui: &mut Ui,
    ctx: &egui::Context,
    pal: &Palette,
    rect: Rect,
    state: &mut GeminiState,
    saved_key: &str,
    active_model: &mut String,
    doc_text: &str,
    selected_text: &str,
) -> Vec<GeminiAction> {
    let has_sel = !selected_text.trim().is_empty();
    let effective_ctx = if has_sel { selected_text } else { doc_text };
    let mut actions = Vec::new();
    if !state.key_synced {
        state.key_draft = saved_key.to_string();
        state.key_synced = true;
    }

    paint_card(ui.painter(), rect, 12, pal.card, pal.border, pal.shadow);
    let inner_rect = rect.shrink(12.0);
    let mut drawer = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

    // Top sparkle accent hairline.
    drawer.painter().rect_filled(
        Rect::from_min_size(rect.min + Vec2::new(14.0, 0.0), Vec2::new(rect.width() - 28.0, 3.0)),
        CornerRadius::same(2),
        pal.accent,
    );

    drawer.horizontal(|ui| {
        ui.label(egui::RichText::new("✦ Gemini").size(15.0).strong().color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").on_hover_text("Close Gemini (Ctrl+Shift+G)").clicked() {
                state.open = false;
            }
            if ui
                .selectable_label(state.show_settings, "Key")
                .on_hover_text("Configure Gemini API key & model")
                .clicked()
            {
                state.show_settings = !state.show_settings;
            }
            if !state.messages.is_empty() && ui.small_button("Clear").clicked() {
                state.messages.clear();
            }
        });
    });

    let key_info = resolve_api_key(saved_key);
    if let Some((_, src)) = key_info.as_ref() {
        muted_caption(&mut drawer, &format!("Model: {active_model}  •  Key via {src}"), pal);
    } else {
        drawer.label(
            egui::RichText::new("Add a Gemini API key below (or set GEMINI_API_KEY).")
                .size(10.8)
                .color(pal.saffron),
        );
    }
    drawer.add_space(6.0);

    // Inline API key & model settings panel.
    if state.show_settings || key_info.is_none() {
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(&mut drawer, |ui| {
                ui.label(egui::RichText::new("Gemini API Key").size(11.5).strong().color(pal.ink));
                ui.add(
                    egui::TextEdit::singleline(&mut state.key_draft)
                        .password(true)
                        .hint_text("Paste AIza… key from aistudio.google.com/apikey")
                        .desired_width(ui.available_width()),
                );
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Model").size(11.0).color(pal.ink_muted));
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in GEMINI_MODELS {
                        if ui.selectable_label(active_model == id, *label).clicked() {
                            *active_model = (*id).to_string();
                        }
                    }
                });
                ui.add_space(6.0);
                if accent_button(ui, "Save Key & Model", pal) {
                    actions.push(GeminiAction::SaveSettings {
                        api_key: state.key_draft.trim().to_string(),
                        model: active_model.clone(),
                    });
                    state.show_settings = false;
                }
            });
        drawer.add_space(8.0);
    }

    // One-click document/selection actions.
    if has_sel {
        drawer.label(
            egui::RichText::new(format!("Selection mode ({} chars) — quick actions target selection", selected_text.chars().count()))
                .size(10.0)
                .color(pal.green),
        );
        drawer.add_space(3.0);
    }
    drawer.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
        let busy = state.inflight.is_some();
        for (label, prompt) in [
            ("Summarize", "Summarize this text in 4 crisp bullet points."),
            ("Polish", "Rewrite and polish the text for clarity, grammar, and professional tone."),
            ("हिंदी", "Translate the text into natural, formal Hindi (Devanagari)."),
            ("Grammar", "Fix all spelling and grammar errors and return only the corrected text."),
            ("Govt OM", "Format the key points as a formal Government of India Office Memorandum."),
        ] {
            if ui
                .add_enabled(!busy && key_info.is_some(), egui::Button::new(egui::RichText::new(label).size(10.8)))
                .clicked()
                && let Some((ref key, _)) = key_info
            {
                state.send_prompt(ctx, prompt.to_string(), effective_ctx, key.clone(), active_model.clone());
                actions.push(GeminiAction::Status(format!("Asking Gemini: {label}…")));
            }
        }
    });
    drawer.add_space(8.0);

    // Reserve space at bottom for composer.
    let composer_h = 98.0;
    let chat_h = (drawer.available_height() - composer_h).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("bo-gemini-chat")
        .max_height(chat_h)
        .stick_to_bottom(true)
        .show(&mut drawer, |ui| {
            if state.messages.is_empty() && state.inflight.is_none() {
                ui.add_space(12.0);
                muted_caption(
                    ui,
                    "Ask Gemini to draft, summarize, rewrite, or translate your Bharat Office document. \
                     Use Insert to add any reply straight into your page.",
                    pal,
                );
            }
            for msg in &state.messages {
                let (bg, border, role_label, role_col) = match msg.role {
                    ChatRole::User => (pal.card_alt, pal.border, "You", pal.ink_muted),
                    ChatRole::Gemini => (pal.card_hover, pal.accent, "✦ Gemini", pal.accent),
                    ChatRole::Error => (pal.card_alt, pal.danger, "Error", pal.danger),
                };
                egui::Frame::NONE
                    .fill(bg)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(role_label).size(10.0).strong().color(role_col));
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(&msg.text)
                                .size(11.6)
                                .color(if matches!(msg.role, ChatRole::Error) { pal.danger } else { pal.ink }),
                        );
                        if matches!(msg.role, ChatRole::Gemini) {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if has_sel
                                    && ui
                                        .small_button("Replace Sel.")
                                        .on_hover_text("Replace highlighted text in place")
                                        .clicked()
                                {
                                    actions.push(GeminiAction::ReplaceSelection(msg.text.clone()));
                                }
                                if ui.small_button("Insert").on_hover_text("Insert reply into document").clicked() {
                                    actions.push(GeminiAction::InsertText(msg.text.clone()));
                                }
                                if ui.small_button("Copy").on_hover_text("Copy reply to clipboard").clicked() {
                                    actions.push(GeminiAction::CopyText(msg.text.clone()));
                                }
                            });
                        }
                    });
                ui.add_space(6.0);
            }
            if state.inflight.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(egui::RichText::new("Gemini is thinking…").size(11.2).color(pal.ink_muted));
                });
            }
        });

    drawer.add_space(6.0);
    drawer.checkbox(&mut state.include_doc_context, egui::RichText::new("Include document text").size(10.5).color(pal.ink_muted));
    let edit_resp = drawer.add(
        egui::TextEdit::multiline(&mut state.prompt)
            .desired_rows(2)
            .desired_width(drawer.available_width())
            .hint_text("Ask Gemini anything… (Ctrl+Enter to send)"),
    );
    let send_shortcut = edit_resp.has_focus()
        && drawer.input(|i| i.key_pressed(egui::Key::Enter) && (i.modifiers.ctrl || i.modifiers.command));
    drawer.add_space(4.0);
    drawer.horizontal(|ui| {
        let can_send = state.inflight.is_none() && !state.prompt.trim().is_empty() && key_info.is_some();
        let clicked = ui
            .add_enabled(
                can_send,
                egui::Button::new(egui::RichText::new("Send to Gemini").size(11.5).strong().color(Color32::WHITE))
                    .fill(if can_send { pal.accent } else { pal.border })
                    .corner_radius(CornerRadius::same(6)),
            )
            .clicked();
        if (clicked || (send_shortcut && can_send))
            && let Some((key, _)) = key_info
        {
            let prompt = std::mem::take(&mut state.prompt);
            state.send_prompt(ctx, prompt, effective_ctx, key, active_model.clone());
            actions.push(GeminiAction::Status("Asking Gemini…".into()));
        }
    });

    actions
}

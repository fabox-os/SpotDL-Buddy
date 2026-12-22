//! egui front end.
use crate::config::{self, Settings, AUDIO_PROVIDERS, BITRATES, FORMATS, LOG_LEVELS, LYRICS_PROVIDERS};
use crate::downloader::{Downloader, Progress};
use crate::i18n::{self, t, tf};
use crate::song::Song;
use crate::spotify::Spotify;
use crate::theme::{self, bold, icon, regular, Icon};
use anyhow::{Context, Result};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, ViewportCommand};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Search,
    Queue,
    Library,
    Settings,
    Tools,
    Log,
}

#[derive(Default)]
struct Shared {
    results: Mutex<Vec<Song>>,
    status: Mutex<String>,
    busy: AtomicUsize,
}

struct App {
    settings: Settings,
    spotify: Arc<Spotify>,
    progress: Arc<Progress>,
    shared: Arc<Shared>,
    tab: Tab,
    query: String,
    operation: &'static str,
    library_query: String,
    sync_file: String,
    favourites: Vec<Song>,
    selected: usize,
    preview: Option<Preview>,
    /// The language setting the fonts and texts were last set up for.
    language: String,
}

/// A song being played: yt-dlp feeds ffplay. Dropping it stops both.
struct Preview {
    id: String,
    children: Arc<Mutex<Vec<Child>>>,
    stopped: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        for child in self.children.lock().unwrap().iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Run a job on a background thread, reporting failures in the status bar.
fn spawn(ctx: &egui::Context, shared: &Arc<Shared>, label: &str, job: impl FnOnce() -> Result<String> + Send + 'static) {
    let (ctx, shared, label) = (ctx.clone(), shared.clone(), label.to_string());
    shared.busy.fetch_add(1, Ordering::SeqCst);
    *shared.status.lock().unwrap() = format!("{label}…");
    std::thread::spawn(move || {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
        *shared.status.lock().unwrap() = match outcome {
            Ok(Ok(message)) => message,
            Ok(Err(e)) => {
                log::error!("{label}: {e:#}");
                tf("{} failed: {}", &[&label, &format!("{e:#}")])
            }
            Err(_) => tf("{} crashed, see the terminal", &[&label]),
        };
        shared.busy.fetch_sub(1, Ordering::SeqCst);
        ctx.request_repaint();
    });
}

fn optional(ui: &mut egui::Ui, label: &str, value: &mut Option<String>) {
    ui.label(t(label));
    let mut text = value.clone().unwrap_or_default();
    if ui.add(egui::TextEdit::singleline(&mut text).desired_width(360.0)).changed() {
        *value = (!text.is_empty()).then_some(text);
    }
    ui.end_row();
}

fn text(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(t(label));
    ui.add(egui::TextEdit::singleline(value).desired_width(360.0));
    ui.end_row();
}

fn combo(ui: &mut egui::Ui, label: &str, value: &mut String, choices: &[&str]) {
    ui.label(t(label));
    egui::ComboBox::from_id_salt(label).selected_text(t(value)).show_ui(ui, |ui| {
        for c in choices {
            ui.selectable_value(value, c.to_string(), t(c));
        }
    });
    ui.end_row();
}

fn optional_combo(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, choices: &[&str]) {
    let mut current = value.clone().unwrap_or_else(|| "(none)".into());
    let mut all = vec!["(none)"];
    all.extend(choices);
    combo(ui, label, &mut current, &all);
    *value = (current != "(none)").then_some(current);
}

/// Checkboxes for an ordered list (the order of ticking is the fallback order).
fn multi(ui: &mut egui::Ui, label: &str, value: &mut Vec<String>, choices: &[&str]) {
    ui.label(t(label));
    ui.horizontal(|ui| {
        for c in choices {
            let position = value.iter().position(|v| v == c);
            let mut on = position.is_some();
            let title = match position {
                Some(i) if value.len() > 1 => format!("{c} ({})", i + 1),
                _ => c.to_string(),
            };
            if ui.checkbox(&mut on, title).changed() {
                if on {
                    value.push(c.to_string());
                } else {
                    value.retain(|v| v != c);
                }
            }
        }
    });
    ui.end_row();
}

fn optional_list(ui: &mut egui::Ui, label: &str, value: &mut Option<Vec<String>>) {
    let id = ui.make_persistent_id(label);
    ui.label(t(label));
    let mut shown = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.clone().unwrap_or_default().join(", "));
    if ui.add(egui::TextEdit::singleline(&mut shown).desired_width(360.0).hint_text(t("comma separated"))).changed() {
        let items: Vec<String> = shown.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        *value = (!items.is_empty()).then_some(items);
    }
    ui.data_mut(|d| d.insert_temp(id, shown));
    ui.end_row();
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> App {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(ZOOM);
        let favourites = std::fs::read(config::favourites_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let spotify = Arc::new(Spotify::new(&settings));
        let mut app = App {
            settings,
            spotify,
            progress: Arc::default(),
            shared: Arc::default(),
            tab: Tab::Search,
            query: String::new(),
            operation: "download",
            library_query: String::new(),
            sync_file: String::new(),
            favourites,
            selected: 0,
            preview: None,
            language: String::new(),
        };
        app.apply_language(&cc.egui_ctx);
        app
    }

    /// Load the fonts and texts of the chosen language, or of the system's.
    fn apply_language(&mut self, ctx: &egui::Context) {
        self.language = self.settings.language.clone();
        let code = if self.language == i18n::AUTO { i18n::detect() } else { &self.language };
        let readable = theme::install(ctx, code);
        i18n::set(if readable { code } else { "en" });
        let mut status = self.shared.status.lock().unwrap();
        status.clear();
        if !readable {
            *status = "No font for this language was found, showing English.".into();
        }
    }

    fn downloader(settings: Settings, spotify: Arc<Spotify>, progress: Arc<Progress>) -> Result<Downloader> {
        let mut dl = Downloader::new(settings, spotify)?;
        dl.progress = progress;
        Ok(dl)
    }

    /// Run one of the command line operations in the background.
    fn operation(&mut self, ctx: &egui::Context, operation: &'static str, settings: Settings, query: Vec<String>) {
        let (spotify, progress) = (self.spotify.clone(), self.progress.clone());
        progress.cancel.store(false, Ordering::SeqCst);
        if matches!(operation, "download" | "sync") {
            self.tab = Tab::Queue;
        } else {
            self.tab = Tab::Log;
        }
        spawn(ctx, &self.shared, t(operation), move || {
            let mut dl = Self::downloader(settings, spotify.clone(), progress)?;
            crate::ops::run(operation, &mut dl, &query)?;
            spotify.save_cache();
            Ok(tf("{} finished", &[&t(operation)]))
        });
    }

    fn download(&mut self, ctx: &egui::Context, songs: Vec<Song>) {
        let (settings, spotify, progress) = (self.settings.clone(), self.spotify.clone(), self.progress.clone());
        progress.cancel.store(false, Ordering::SeqCst);
        spawn(ctx, &self.shared, t("Download"), move || {
            let dl = Self::downloader(settings, spotify.clone(), progress)?;
            let results = dl.download_multiple(songs)?;
            spotify.save_cache();
            let ok = results.iter().filter(|r| r.1.is_some()).count();
            Ok(tf("Downloaded {} of {}", &[&ok, &results.len()]))
        });
    }

    fn find(&mut self, ctx: &egui::Context) {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }
        let (settings, spotify, shared) = (self.settings.clone(), self.spotify.clone(), self.shared.clone());
        shared.results.lock().unwrap().clear();
        spawn(ctx, &self.shared, t("Search"), move || {
            let songs = crate::search::find(&settings, &spotify, &query)?;
            let message = tf("{} songs found", &[&songs.len()]);
            *shared.results.lock().unwrap() = songs;
            Ok(message)
        });
    }

    fn toggle_favourite(&mut self, song: &Song) {
        match self.favourites.iter().position(|f| f.id() == song.id()) {
            Some(i) => drop(self.favourites.remove(i)),
            None => self.favourites.push(song.clone()),
        }
        let saved = serde_json::to_vec_pretty(&self.favourites)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(std::fs::write(config::favourites_file(), json)?));
        if let Err(e) = saved {
            *self.shared.status.lock().unwrap() = tf("Could not save favourites: {}", &[&e]);
        }
    }

    /// Start playing a song, or stop it if it is the one playing.
    fn play(&mut self, ctx: &egui::Context, song: Song) {
        let same = self.preview.as_ref().is_some_and(|p| p.id == song.id());
        self.preview = None;
        if same {
            return;
        }
        let preview = Preview { id: song.id().to_string(), children: Arc::default(), stopped: Arc::default() };
        let (children, stopped) = (preview.children.clone(), preview.stopped.clone());
        self.preview = Some(preview);
        let (settings, spotify, progress) = (self.settings.clone(), self.spotify.clone(), self.progress.clone());
        spawn(ctx, &self.shared, t("Play"), move || {
            let name = song.display_name();
            let url = match &song.download_url {
                Some(url) => url.clone(),
                None => Self::downloader(settings.clone(), spotify, progress)?.search(&song)?,
            };
            let ffplay = crate::ffmpeg::which("ffplay")
                .or_else(|| crate::ffmpeg::local("ffplay"))
                .context("ffplay is needed to play songs (it comes with a system FFmpeg)")?;
            let mut source = crate::ytdlp::command(&settings)?
                .args(["-q", "-f", "bestaudio/best", "--no-playlist", "-o", "-", "--", &url])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let audio = source.stdout.take().context("no audio stream")?;
            let player = crate::ffmpeg::helper(ffplay)
                .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-i", "pipe:0"])
                .stdin(audio)
                .spawn();
            let mut running = children.lock().unwrap();
            running.push(source);
            running.push(player?);
            if stopped.load(Ordering::SeqCst) {
                for child in running.iter_mut() {
                    let _ = child.kill();
                }
            }
            Ok(tf("Playing {}", &[&name]))
        });
    }

    fn search_tab(&mut self, ui: &mut egui::Ui, window: Rect) {
        let p = ui.painter().clone();
        let left = window.left();
        let top = window.top();
        let right = window.right();

        // search field
        let field = Rect::from_min_max(
            pos2(left + 80.0, top + 247.0),
            pos2((left + 1032.0).min(right - 40.0), top + 305.0),
        );
        p.rect_filled(field, 29.0, Color32::from_rgb(34, 32, 68));
        p.rect_stroke(field, 29.0, Stroke::new(1.5_f32, theme::ACCENT_2), egui::StrokeKind::Inside);
        icon(&p, Icon::Search, pos2(field.left() + 44.0, field.center().y), 24.0, theme::TEXT);
        let wide = (text_width(&p, t("Search"), bold(22.0)) + 56.0).max(132.0);
        let submit = Rect::from_min_max(pos2(field.right() - wide, field.top()), field.max);
        let edit_rect = Rect::from_min_max(pos2(field.left() + 76.0, field.top() + 13.0), pos2(submit.left() - 56.0, field.bottom() - 13.0));
        let edit = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut self.query)
                .font(regular(23.0))
                .frame(false)
                .vertical_align(egui::Align::Center)
                .hint_text(t("Song name, Spotify or YouTube link, album:…")),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !self.query.is_empty() {
            let clear = Rect::from_center_size(pos2(submit.left() - 30.0, field.center().y), vec2(34.0, 34.0));
            let response = ui.interact(clear, ui.id().with("clear"), Sense::click()).on_hover_text(t("Clear"));
            icon(&p, Icon::Close, clear.center(), 19.0, if response.hovered() { theme::ACCENT_EDGE } else { theme::TEXT });
            if response.clicked() {
                self.query.clear();
                self.shared.results.lock().unwrap().clear();
                self.shared.status.lock().unwrap().clear();
            }
        }
        if button(ui, submit, 29.0, None, t("Search"), bold(22.0), true) || enter {
            self.selected = 0;
            self.find(ui.ctx());
        }

        // heading
        let y = top + 334.0;
        let results = self.shared.results.lock().unwrap().clone();
        let showing_favourites = results.is_empty() && self.query.is_empty() && !self.favourites.is_empty();
        let songs = if showing_favourites { self.favourites.clone() } else { results };
        let status = self.shared.status.lock().unwrap().clone();
        let heading = if !status.is_empty() {
            status
        } else if showing_favourites {
            tf("{} favourites", &[&songs.len()])
        } else if !songs.is_empty() {
            tf("{} songs found", &[&songs.len()])
        } else {
            String::new()
        };
        let download_all = tf("Download all ({})", &[&songs.len()]);
        let wide = (text_width(&p, &download_all, bold(19.0)) + 76.0).max(242.0);
        let all = Rect::from_min_size(pos2(right - 37.0 - wide, y), vec2(wide, 45.0));
        let room = if songs.len() > 1 { all.left() - left - 60.0 } else { window.width() - 80.0 };
        elided(&p, pos2(left + 39.0, y + 22.0), &heading, bold(23.0), theme::TEXT, room);
        let mut chosen = None;
        if songs.len() > 1 && button(ui, all, 12.0, Some(Icon::Download), &download_all, bold(19.0), true) {
            chosen = Some(songs.clone());
        }
        if songs.is_empty() {
            return;
        }

        // results
        let list = Rect::from_min_max(pos2(left + 30.0, y + 58.0), pos2(right - 28.0, window.bottom() - 38.0));
        // whole rows only, so none is cut off at the bottom
        let height = songs.len().min((list.height() / ROW).max(1.0) as usize) as f32 * ROW;
        let frame = Rect::from_min_size(list.min, vec2(list.width(), height));
        p.rect_filled(frame, 18.0, theme::PANEL);
        p.rect_stroke(frame, 18.0, Stroke::new(1.2_f32, theme::BORDER), egui::StrokeKind::Outside);
        let mut favourite = None;
        let mut play = None;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(frame));
        child.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut child, ROW, songs.len(), |ui, rows| {
            for i in rows {
                let song = &songs[i];
                let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let p = ui.painter().clone();
                if i == self.selected || ui.rect_contains_pointer(row) {
                    p.rect_filled(row, if i == 0 { 18.0 } else { 0.0 }, theme::SELECTED);
                }
                if i + 1 < songs.len() {
                    p.hline(row.left() + 16.0..=row.right() - 16.0, row.bottom(), Stroke::new(1.0_f32, theme::BORDER));
                }
                if response.clicked() {
                    self.selected = i;
                }
                if response.double_clicked() {
                    play = Some(song.clone());
                }
                let link = if song.url.is_empty() { song.download_url.clone().unwrap_or_default() } else { song.url.clone() };
                response.context_menu(|ui| {
                    if ui.button(t("Open link")).clicked() {
                        let _ = open::that_detached(&link);
                        ui.close_menu();
                    }
                    if ui.button(t("Copy link")).clicked() {
                        ui.ctx().copy_text(link.clone());
                        ui.close_menu();
                    }
                });
                let mid = row.center().y;
                thumbnail(ui, Rect::from_min_size(pos2(row.left() + 18.0, mid - 30.0), vec2(128.0, 60.0)), song.cover_url.as_deref());

                let playing = self.preview.as_ref().is_some_and(|v| v.id == song.id());
                let which = if playing { Icon::Stop } else { Icon::Play };
                if round_button(ui, pos2(row.left() + 189.0, mid), which, i) {
                    play = Some(song.clone());
                }

                let x = row.left() + 235.0;
                let end = row.right() - 160.0;
                let explicit = if song.explicit == Some(true) { "  [E]" } else { "" };
                let source = if song.url.is_empty() { "  · YouTube" } else { "" };
                elided(&p, pos2(x, mid - 15.0), &format!("{}{explicit}{source}", song.name), bold(20.0), theme::TEXT, end - x);
                let line = mid + 13.0;
                icon(&p, Icon::Person, pos2(x + 10.0, line), 17.0, theme::MUTED);
                let used = elided(&p, pos2(x + 28.0, line), &song.artists.join(", "), regular(16.0), theme::MUTED, (end - x) * 0.45);
                let album = song.album_name.as_deref().unwrap_or_default();
                if !album.is_empty() {
                    let mut at = x + 28.0 + used + 18.0;
                    p.circle_filled(pos2(at, line), 2.0, theme::MUTED);
                    at += 27.0;
                    icon(&p, Icon::Disc, pos2(at, line), 18.0, theme::MUTED);
                    elided(&p, pos2(at + 19.0, line), album, regular(16.0), theme::MUTED, end - at - 19.0);
                }

                let heart = Rect::from_center_size(pos2(row.right() - 122.0, mid), vec2(47.0, 41.0));
                let liked = self.favourites.iter().any(|f| f.id() == song.id());
                let response = ui.interact(heart, ui.id().with(("heart", i)), Sense::click()).on_hover_text(t("Favourite"));
                p.rect_filled(heart, 14.0, if response.hovered() { theme::SELECTED } else { theme::BUTTON });
                p.rect_stroke(heart, 14.0, Stroke::new(1.0_f32, theme::BORDER), egui::StrokeKind::Inside);
                let (which, color) = if liked { (Icon::HeartFull, theme::ACCENT_EDGE) } else { (Icon::Heart, theme::TEXT) };
                icon(&p, which, heart.center(), 22.0, color);
                if response.clicked() {
                    favourite = Some(song.clone());
                }
                let get = Rect::from_center_size(pos2(row.right() - 53.0, mid), vec2(59.0, 40.0));
                if button(ui, get, 14.0, Some(Icon::Download), "", bold(1.0), true) {
                    chosen = Some(vec![song.clone()]);
                }
            }
        });
        if let Some(song) = favourite {
            self.toggle_favourite(&song);
        }
        if let Some(song) = play {
            self.play(ui.ctx(), song);
        }
        if let Some(songs) = chosen {
            self.download(ui.ctx(), songs);
        }
    }

    /// Background, title bar, navigation and the resize edges of the borderless window.
    fn chrome(&mut self, ui: &mut egui::Ui, window: Rect) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let radius = if maximized { 0.0 } else { 18.0 };
        theme::gradient(&p, window.shrink(0.7), radius, theme::BG_TOP, theme::BG_BOTTOM, theme::BORDER);
        theme::waves(&p, window);
        let (left, top, right) = (window.left(), window.top(), window.right());

        let bar = Rect::from_min_max(window.min, pos2(right, top + 64.0));
        let drag = ui.interact(bar, ui.id().with("titlebar"), Sense::click_and_drag());
        if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        theme::logo(&p, pos2(left + 64.0, top + 34.0), theme::ACCENT);
        p.text(pos2(left + 100.0, top + 33.0), Align2::LEFT_CENTER, "SpotDL Buddy", bold(33.0), theme::TEXT);

        for (i, which) in [Icon::Minimize, Icon::Maximize, Icon::Close].into_iter().enumerate() {
            let c = pos2(right - 154.0 + 58.5 * i as f32, top + 31.0);
            let response = ui.interact(Rect::from_center_size(c, vec2(40.0, 40.0)), ui.id().with(("window", i)), Sense::click());
            let fill = match (response.hovered(), which) {
                (true, Icon::Close) => Color32::from_rgb(196, 64, 96),
                (true, _) => theme::SELECTED,
                _ => theme::BUTTON,
            };
            p.circle_filled(c, 19.5, fill);
            icon(&p, which, c, 18.0, theme::TEXT);
            if response.clicked() {
                ctx.send_viewport_cmd(match which {
                    Icon::Minimize => ViewportCommand::Minimized(true),
                    Icon::Maximize => ViewportCommand::Maximized(!maximized),
                    _ => ViewportCommand::Close,
                });
            }
        }

        // each button keeps its size in the design unless its translation needs more room
        let entries = [
            (Tab::Search, t("Search"), Icon::Search, 176.0),
            (Tab::Queue, t("Downloads"), Icon::Download, 192.0),
            (Tab::Library, t("Operations"), Icon::Refresh, 193.0),
            (Tab::Settings, t("Settings"), Icon::Gear, 166.0),
            (Tab::Tools, t("Tools"), Icon::Tools, 145.0),
            (Tab::Log, t("Log"), Icon::Log, 124.0),
        ];
        let room = window.width() - 70.0;
        let mut size = 20.0;
        let widths = loop {
            let needed = |label: &str| text_width(&p, label, regular(size)) + 72.0;
            let mut widths: Vec<f32> = entries.iter().map(|e| needed(e.1).max(e.3)).collect();
            if widths.iter().sum::<f32>() + 75.0 > room {
                widths = entries.iter().map(|e| needed(e.1)).collect();
            }
            if widths.iter().sum::<f32>() + 75.0 <= room || size <= 14.0 {
                break widths;
            }
            size -= 1.0;
        };
        let mut x = left + 40.0;
        for ((tab, name, which, _), width) in entries.into_iter().zip(widths) {
            let rect = Rect::from_min_size(pos2(x, top + 69.0), vec2(width, 50.0));
            if button(ui, rect, 14.0, Some(which), name, regular(size), self.tab == tab) {
                self.tab = tab;
            }
            x += width + 15.0;
        }

        let (title, subtitle) = match self.tab {
            Tab::Search => (t("Find and download your music"), t("Search for songs, albums, or artists and download them with SpotDL Buddy.")),
            Tab::Queue => (t("Your downloads"), t("Follow the progress of every song in the queue.")),
            Tab::Library => (t("Run an operation"), t("Download, save, sync, update metadata or print links.")),
            Tab::Settings => (t("Settings"), t("Choose how songs are found, converted and named.")),
            Tab::Tools => (t("Tools"), t("Install helpers, check for updates and create a config file.")),
            Tab::Log => (t("Log"), t("What SpotDL Buddy has been doing.")),
        };
        // long translations are made smaller so they stay clear of the artwork
        let room = window.width() - if window.width() >= 1240.0 { 520.0 } else { 120.0 };
        for (text, x, y, size, strong, color) in
            [(title, 78.0, 170.0, 36.0, true, theme::TEXT), (subtitle, 79.0, 207.0, 22.0, false, theme::MUTED)]
        {
            let font = |size| if strong { bold(size) } else { regular(size) };
            let size = size * (room / text_width(&p, text, font(size))).min(1.0);
            p.text(pos2(left + x, top + y), Align2::LEFT_CENTER, text, font(size), color);
        }
        if window.width() >= 1240.0 {
            theme::mascot(&p, pos2(right - 226.0, top + 217.0));
        }

        if !maximized {
            use egui::viewport::ResizeDirection as D;
            let edge = 6.0;
            if let Some(at) = ctx.input(|i| i.pointer.hover_pos()) {
                let (w, e) = (at.x < window.left() + edge, at.x > window.right() - edge);
                let (n, s) = (at.y < window.top() + edge, at.y > window.bottom() - edge);
                let target = match (n, s, w, e) {
                    (true, _, true, _) => Some((D::NorthWest, egui::CursorIcon::ResizeNorthWest)),
                    (true, _, _, true) => Some((D::NorthEast, egui::CursorIcon::ResizeNorthEast)),
                    (_, true, true, _) => Some((D::SouthWest, egui::CursorIcon::ResizeSouthWest)),
                    (_, true, _, true) => Some((D::SouthEast, egui::CursorIcon::ResizeSouthEast)),
                    (true, ..) => Some((D::North, egui::CursorIcon::ResizeNorth)),
                    (_, true, ..) => Some((D::South, egui::CursorIcon::ResizeSouth)),
                    (_, _, true, _) => Some((D::West, egui::CursorIcon::ResizeWest)),
                    (_, _, _, true) => Some((D::East, egui::CursorIcon::ResizeEast)),
                    _ => None,
                };
                if let Some((direction, cursor)) = target {
                    ctx.set_cursor_icon(cursor);
                    if ctx.input(|i| i.pointer.primary_pressed()) {
                        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
                    }
                }
            }
        }
    }

    fn queue_tab(&mut self, ui: &mut egui::Ui) {
        let items = self.progress.items.lock().unwrap().clone();
        ui.horizontal(|ui| {
            let done = items.iter().filter(|i| i.done).count();
            ui.label(tf("{}/{} complete", &[&done, &items.len()]));
            if ui.button(t("Cancel pending")).clicked() {
                self.progress.cancel.store(true, Ordering::SeqCst);
            }
            if ui.add_enabled(self.shared.busy.load(Ordering::SeqCst) == 0, egui::Button::new(t("Clear"))).clicked() {
                self.progress.items.lock().unwrap().clear();
            }
        });
        if items.is_empty() {
            ui.label(t("No downloads are queued. Search for a song to begin."));
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for item in items {
                ui.separator();
                ui.horizontal(|ui| {
                    cover(ui, item.cover.as_deref());
                    ui.vertical(|ui| {
                        ui.strong(format!("{} - {}", item.name, item.artist));
                        ui.weak(&item.album);
                        let color = if item.failed { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
                        ui.colored_label(color, i18n::progress(&item.message));
                        ui.add(egui::ProgressBar::new(item.progress as f32 / 100.0).show_percentage().desired_width(420.0));
                        if let Some(path) = &item.path {
                            if ui.small_button(t("Open folder")).clicked() {
                                let dir = std::path::absolute(path).ok().and_then(|p| p.parent().map(|p| p.to_path_buf()));
                                if let Some(dir) = dir {
                                    let _ = open::that_detached(dir);
                                }
                            }
                        }
                    });
                });
            }
        });
    }

    fn library_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(t("Run any operation on one or more queries (one per line)."));
        egui::ComboBox::new("operation", t("Operation")).selected_text(t(self.operation)).show_ui(ui, |ui| {
            for op in ["download", "save", "sync", "meta", "url"] {
                ui.selectable_value(&mut self.operation, op, t(op));
            }
        });
        ui.label(match self.operation {
            "download" => t("Download the songs and embed metadata."),
            "save" => t("Save the songs' metadata to a .spotdl file."),
            "sync" => t("Keep a folder in step with a playlist. Give a query + sync file the first time, later just the .spotdl file."),
            "meta" => t("Update the metadata of audio files or folders."),
            _ => t("Print the download URL of each song (see Log)."),
        });
        ui.add(egui::TextEdit::multiline(&mut self.library_query).desired_rows(5).desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            if ui.button(t("Add files…")).clicked() {
                for f in rfd::FileDialog::new().pick_files().unwrap_or_default() {
                    self.library_query.push_str(&format!("\n{}", f.display()));
                }
            }
            if ui.button(t("Add folder…")).clicked() {
                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                    self.library_query.push_str(&format!("\n{}", f.display()));
                }
            }
        });
        if matches!(self.operation, "save" | "sync") {
            ui.horizontal(|ui| {
                ui.label(t("Save file"));
                ui.add(egui::TextEdit::singleline(&mut self.sync_file).desired_width(360.0).hint_text("list.spotdl"));
                if ui.button(t("Choose…")).clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("spotdl", &["spotdl"]).save_file() {
                        self.sync_file = f.display().to_string();
                    }
                }
            });
        }
        if ui.button(t("Run")).clicked() {
            let query: Vec<String> =
                self.library_query.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            let mut settings = self.settings.clone();
            if matches!(self.operation, "save" | "sync") && !self.sync_file.is_empty() {
                settings.save_file = Some(self.sync_file.clone());
            }
            self.operation(ui.ctx(), self.operation, settings, query);
        }
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(t("Apply")).clicked() {
                self.spotify = Arc::new(Spotify::new(&self.settings));
                crate::logger::set_level(&self.settings.log_level);
                *self.shared.status.lock().unwrap() = t("Settings applied").into();
            }
            if ui.button(t("Apply and save to config.json")).clicked() {
                self.spotify = Arc::new(Spotify::new(&self.settings));
                crate::logger::set_level(&self.settings.log_level);
                // saved settings are meant to be there again next time
                self.settings.load_config = true;
                *self.shared.status.lock().unwrap() = match config::write_config(&self.settings) {
                    Ok(()) => tf("Saved {}", &[&config::config_file().display()]),
                    Err(e) => tf("Could not save: {}", &[&e]),
                };
            }
            if ui.button(t("Reset to defaults")).clicked() {
                self.settings = Settings::default();
            }
        });
        let shared = self.shared.clone();
        let s = &mut self.settings;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("Language"));
                let name = |code: &str| {
                    i18n::LANGUAGES.iter().find(|l| l.0 == code).map_or(t("Automatic (system)"), |l| l.1).to_string()
                };
                let before = s.language.clone();
                egui::ComboBox::from_id_salt("language").width(220.0).height(360.0).selected_text(name(&s.language)).show_ui(ui, |ui| {
                    for code in std::iter::once(i18n::AUTO).chain(i18n::LANGUAGES.iter().map(|l| l.0)) {
                        ui.selectable_value(&mut s.language, code.to_string(), name(code));
                    }
                });
                if s.language != before {
                    if let Err(e) = config::save_language(&s.language) {
                        *shared.status.lock().unwrap() = tf("Could not save: {}", &[&e]);
                    }
                }
            });
            let section = |ui: &mut egui::Ui, name: &str, open: bool, body: &mut dyn FnMut(&mut egui::Ui)| {
                egui::CollapsingHeader::new(t(name)).id_salt(name).default_open(open).show(ui, |ui| {
                    egui::Grid::new(name).num_columns(2).striped(true).show(ui, |ui| body(ui));
                });
            };
            section(ui, "Output", true, &mut |ui| {
                text(ui, "Output template", &mut s.output);
                ui.label("");
                if ui.button(t("Choose output folder…")).clicked() {
                    if let Some(f) = rfd::FileDialog::new().pick_folder() {
                        s.output = format!("{}/{{artists}} - {{title}}.{{output-ext}}", f.display());
                    }
                }
                ui.end_row();
                combo(ui, "Format", &mut s.format, &FORMATS);
                optional_combo(ui, "Bitrate", &mut s.bitrate, &BITRATES);
                combo(ui, "Overwrite", &mut s.overwrite, &["skip", "force", "metadata"]);
                optional_combo(ui, "Restrict filenames", &mut s.restrict, &["strict", "ascii", "none"]);
                ui.label(t("Max filename length"));
                let mut n = s.max_filename_length.unwrap_or(0);
                ui.add(egui::DragValue::new(&mut n).range(0..=255));
                s.max_filename_length = (n > 0).then_some(n);
                ui.end_row();
                optional(ui, "M3U file", &mut s.m3u);
                optional(ui, "Save file (.spotdl)", &mut s.save_file);
                optional(ui, "Archive file", &mut s.archive);
                optional(ui, "Save errors to", &mut s.save_errors);
                optional_list(ui, "Detect formats", &mut s.detect_formats);
                text(ui, "ID3 separator", &mut s.id3_separator);
            });
            section(ui, "Sources", true, &mut |ui| {
                multi(ui, "Audio providers", &mut s.audio_providers, &AUDIO_PROVIDERS);
                multi(ui, "Lyrics providers", &mut s.lyrics_providers, &LYRICS_PROVIDERS);
                text(ui, "Genius token", &mut s.genius_token);
                optional(ui, "Search query template", &mut s.search_query);
                optional_combo(ui, "Album type", &mut s.album_type, &["album", "single", "compilation"]);
                optional_list(ui, "Ignore albums", &mut s.ignore_albums);
            });
            section(ui, "Behaviour", false, &mut |ui| {
                ui.label(t("Threads"));
                ui.add(egui::Slider::new(&mut s.threads, 1..=16));
                ui.end_row();
                for (label, value) in [
                    ("Filter results", &mut s.filter_results),
                    ("Only verified results", &mut s.only_verified_results),
                    ("Preload URLs (save)", &mut s.preload),
                    ("SponsorBlock", &mut s.sponsor_block),
                    ("Generate .lrc files", &mut s.generate_lrc),
                    ("Skip explicit songs", &mut s.skip_explicit),
                    ("Skip album art", &mut s.skip_album_art),
                    ("Fetch whole albums", &mut s.fetch_albums),
                    ("Playlist numbering", &mut s.playlist_numbering),
                    ("Playlist numbering, keep track cover", &mut s.playlist_retain_track_cover),
                    ("Scan for existing songs", &mut s.scan_for_songs),
                    ("Use YouTube Music data", &mut s.ytm_data),
                    ("Add unavailable to m3u/archive", &mut s.add_unavailable),
                    ("Force metadata update", &mut s.force_update_metadata),
                    ("Redownload (meta)", &mut s.redownload),
                    ("Sync without deleting", &mut s.sync_without_deleting),
                    ("Sync removes .lrc", &mut s.sync_remove_lrc),
                    ("Create .skip files", &mut s.create_skip_file),
                    ("Respect .skip files", &mut s.respect_skip_file),
                    ("Print errors at the end", &mut s.print_errors),
                ] {
                    ui.label(t(label));
                    ui.checkbox(value, "");
                    ui.end_row();
                }
            });
            section(ui, "Spotify", false, &mut |ui| {
                for (label, value) in [
                    ("Use official Web API", &mut s.use_official_api),
                    ("Log in (user auth)", &mut s.user_auth),
                    ("Headless", &mut s.headless),
                    ("No cache", &mut s.no_cache),
                    ("Use cache file", &mut s.use_cache_file),
                ] {
                    ui.label(t(label));
                    ui.checkbox(value, "");
                    ui.end_row();
                }
                text(ui, "Client id", &mut s.client_id);
                ui.label(t("Client secret"));
                ui.add(egui::TextEdit::singleline(&mut s.client_secret).password(true).desired_width(360.0));
                ui.end_row();
                ui.label(t("Auth token"));
                let mut token = s.auth_token.clone().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut token).password(true).desired_width(360.0)).changed() {
                    s.auth_token = (!token.is_empty()).then_some(token);
                }
                ui.end_row();
                text(ui, "Token cache path", &mut s.cache_path);
                ui.label(t("Max retries"));
                ui.add(egui::DragValue::new(&mut s.max_retries).range(0..=20));
                ui.end_row();
            });
            section(ui, "Programs and network", false, &mut |ui| {
                text(ui, "ffmpeg", &mut s.ffmpeg);
                optional(ui, "ffmpeg arguments", &mut s.ffmpeg_args);
                optional(ui, "yt-dlp arguments", &mut s.yt_dlp_args);
                optional(ui, "Cookie file", &mut s.cookie_file);
                optional(ui, "Proxy (http://ip:port)", &mut s.proxy);
                combo(ui, "Log level", &mut s.log_level, &LOG_LEVELS);
            });
        });
    }

    fn tools_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if ui.button(t("Download FFmpeg")).clicked() {
            spawn(&ctx, &self.shared, t("Downloading FFmpeg"), || {
                Ok(tf("FFmpeg downloaded to {}", &[&crate::ffmpeg::download_ffmpeg()?.display()]))
            });
        }
        if ui.button(t("Download Deno")).clicked() {
            spawn(&ctx, &self.shared, t("Downloading Deno"), || {
                Ok(tf("Deno downloaded to {}", &[&crate::ffmpeg::download_deno()?.display()]))
            });
        }
        if ui.button(t("Check for updates")).clicked() {
            spawn(&ctx, &self.shared, t("Checking for updates"), || {
                let message = crate::ops_update_message()?;
                Ok(match message.strip_prefix("New version available: ") {
                    Some(version) => tf("New version available: {}", &[&version]),
                    None => t("No updates available.").to_string(),
                })
            });
        }
        if ui.button(t("Generate default config.json (overwrites)")).clicked() {
            *self.shared.status.lock().unwrap() = match config::write_config(&Settings::default()) {
                Ok(()) => tf("Config file generated at {}", &[&config::config_file().display()]),
                Err(e) => e.to_string(),
            };
        }
    }
}

/// Sizes in this file are the pixels of the design; the window shows them at this scale.
const ZOOM: f32 = 0.75;
/// Height of one search result.
const ROW: f32 = 71.0;

fn text_width(p: &egui::Painter, text: &str, font: egui::FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font, theme::TEXT).size().x
}

/// One line of text, cut with an ellipsis; returns its width.
fn elided(p: &egui::Painter, left_center: Pos2, text: &str, font: egui::FontId, color: Color32, width: f32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.replace('\n', " "), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = p.layout_job(job);
    let size = galley.size();
    p.galley(left_center - vec2(0.0, size.y / 2.0), galley, color);
    size.x
}

/// A pill shaped button with an optional icon; `primary` gives the purple shading.
fn button(ui: &mut egui::Ui, rect: Rect, radius: f32, symbol: Option<Icon>, label: &str, font: egui::FontId, primary: bool) -> bool {
    let id = ui.id().with(("button", label, rect.min.x as i32, rect.min.y as i32));
    let response = ui.interact(rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if primary {
        let light = if response.hovered() { Color32::from_rgb(166, 112, 250) } else { theme::ACCENT };
        theme::gradient(p, rect, radius, light, theme::ACCENT_2, theme::ACCENT_EDGE);
    } else {
        let fill = if response.hovered() { theme::SELECTED } else { theme::BUTTON };
        theme::gradient(p, rect, radius, fill, fill, theme::BORDER);
    }
    let galley = p.layout_no_wrap(label.to_string(), font, theme::TEXT);
    let size = galley.size();
    let symbol_width = match symbol {
        Some(_) if label.is_empty() => 22.0,
        Some(_) => 36.0,
        None => 0.0,
    };
    let x = rect.center().x - (size.x + symbol_width) / 2.0;
    if let Some(which) = symbol {
        icon(p, which, pos2(x + 11.0, rect.center().y), 22.0, theme::TEXT);
    }
    p.galley(pos2(x + symbol_width, rect.center().y - size.y / 2.0), galley, theme::TEXT);
    response.clicked()
}

fn round_button(ui: &mut egui::Ui, c: Pos2, which: Icon, index: usize) -> bool {
    let rect = Rect::from_center_size(c, vec2(42.0, 42.0));
    let response = ui.interact(rect, ui.id().with(("play", index)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    p.circle_filled(c, 21.0, if response.hovered() { theme::ACCENT_2 } else { theme::BUTTON });
    p.circle_stroke(c, 21.0, Stroke::new(1.0_f32, theme::BORDER));
    icon(p, which, c, 19.0, theme::TEXT);
    response.clicked()
}

/// Cover art cropped to fill `rect`.
fn thumbnail(ui: &mut egui::Ui, rect: Rect, url: Option<&str>) {
    ui.painter().rect_filled(rect, 10.0, theme::BUTTON);
    let Some(url) = url.filter(|u| !u.is_empty()) else {
        icon(ui.painter(), Icon::Disc, rect.center(), 30.0, theme::MUTED);
        return;
    };
    let image = egui::Image::new(url.to_string()).corner_radius(10.0);
    let source = image.load_for_size(ui.ctx(), rect.size()).ok().and_then(|poll| poll.size());
    let Some(source) = source else { return };
    let (have, want) = (source.x / source.y, rect.width() / rect.height());
    let uv = if have > want {
        Rect::from_center_size(pos2(0.5, 0.5), vec2(want / have, 1.0))
    } else {
        Rect::from_center_size(pos2(0.5, 0.45), vec2(1.0, have / want))
    };
    image.uv(uv).paint_at(ui, rect);
}

fn cover(ui: &mut egui::Ui, url: Option<&str>) {
    let size = egui::vec2(60.0, 60.0);
    match url.filter(|u| !u.is_empty()) {
        Some(url) => {
            ui.add(egui::Image::new(url.to_string()).fit_to_exact_size(size));
        }
        None => {
            ui.allocate_space(size);
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // the corners of the window are see-through
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.settings.language != self.language {
            self.apply_language(ctx);
            ctx.request_repaint();
            return; // the new fonts are usable from the next frame
        }
        let busy = self.shared.busy.load(Ordering::SeqCst) > 0;
        if let Some(preview) = &self.preview {
            let mut children = preview.children.lock().unwrap();
            let ended = children.last_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
            drop(children);
            if ended {
                self.preview = None;
                self.shared.status.lock().unwrap().clear();
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let window = ui.max_rect();
            self.chrome(ui, window);
            if self.tab == Tab::Search {
                self.search_tab(ui, window);
                return;
            }
            let panel = Rect::from_min_max(window.min + vec2(30.0, 300.0), window.max - vec2(28.0, 62.0));
            ui.painter().rect_filled(panel, 18.0, theme::PANEL);
            ui.painter().rect_stroke(panel, 18.0, Stroke::new(1.2_f32, theme::BORDER), egui::StrokeKind::Inside);
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(18.0)));
            body.set_clip_rect(panel.shrink(2.0));
            match self.tab {
                Tab::Search => {}
                Tab::Queue => self.queue_tab(&mut body),
                Tab::Library => self.library_tab(&mut body),
                Tab::Settings => self.settings_tab(&mut body),
                Tab::Tools => self.tools_tab(&mut body),
                Tab::Log => {
                    egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show(&mut body, |ui| {
                        for line in crate::logger::lines() {
                            ui.monospace(line);
                        }
                    });
                }
            }
            let status = self.shared.status.lock().unwrap().clone();
            elided(ui.painter(), pos2(window.left() + 40.0, window.bottom() - 31.0), &status, regular(17.0), theme::MUTED, window.width() - 80.0);
        });
        if busy || self.preview.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
}

pub fn run(settings: Settings) -> Result<()> {
    // opened from a menu the app starts in the home folder or the root: save songs with the music instead
    let here = std::env::current_dir().ok();
    if here == dirs::home_dir() || here.as_deref() == Some(std::path::Path::new("/")) {
        if let Some(music) = dirs::audio_dir() {
            let _ = std::env::set_current_dir(music);
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1416.0 * ZOOM, 1111.0 * ZOOM])
            .with_min_inner_size([1180.0 * ZOOM, 760.0 * ZOOM])
            .with_decorations(false)
            .with_transparent(true)
            .with_app_id("io.github.fabox_os.SpotDLBuddy")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?)
            .with_title("SpotDL Buddy"),
        ..Default::default()
    };
    eframe::run_native("SpotDL Buddy", options, Box::new(|cc| Ok(Box::new(App::new(cc, settings)))))
        .map_err(|e| anyhow::anyhow!("Could not open the window: {e}"))
}

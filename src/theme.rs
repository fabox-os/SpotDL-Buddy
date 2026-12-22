//! Colours, fonts, icons and artwork of the window.
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub const BG_TOP: Color32 = Color32::from_rgb(27, 27, 57);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(22, 22, 46);
pub const PANEL: Color32 = Color32::from_rgb(32, 32, 64);
pub const BUTTON: Color32 = Color32::from_rgb(37, 36, 71);
pub const BORDER: Color32 = Color32::from_rgb(61, 60, 100);
pub const SELECTED: Color32 = Color32::from_rgb(54, 49, 94);
pub const TEXT: Color32 = Color32::from_rgb(244, 243, 255);
pub const MUTED: Color32 = Color32::from_rgb(183, 182, 211);
pub const ACCENT: Color32 = Color32::from_rgb(148, 92, 240);
pub const ACCENT_2: Color32 = Color32::from_rgb(92, 92, 216);
pub const ACCENT_EDGE: Color32 = Color32::from_rgb(176, 142, 255);

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// A system font with Chinese, Japanese or Korean glyphs, if the computer has any.
fn cjk_fonts(language: &str) -> Vec<egui::FontData> {
    // the face of a Noto collection that draws the shared characters the right way
    let noto = match language {
        "ja" => 0,
        "ko" => 1,
        _ => 2,
    };
    let files: &[(&str, u32)] = if cfg!(target_os = "windows") {
        &[
            ("C:/Windows/Fonts/msyh.ttc", 0),
            ("C:/Windows/Fonts/YuGothR.ttc", 0),
            ("C:/Windows/Fonts/msgothic.ttc", 0),
            ("C:/Windows/Fonts/malgun.ttf", 0),
        ]
    } else if cfg!(target_os = "macos") {
        &[
            ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
            ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
            ("/Library/Fonts/Arial Unicode.ttf", 0),
        ]
    } else {
        &[
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", noto),
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", noto),
            ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", noto),
            ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", noto),
            ("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", 0),
        ]
    };
    let mut fonts = Vec::new();
    for (path, index) in files {
        if let Ok(bytes) = std::fs::read(path) {
            let mut font = egui::FontData::from_owned(bytes);
            font.index = *index;
            fonts.push(font);
            // one Noto file covers all three languages
            if path.contains("NotoSansCJK") {
                break;
            }
        }
    }
    // other Linux layouts: ask fontconfig
    if fonts.is_empty() && cfg!(all(unix, not(target_os = "macos"))) {
        let tag = match language {
            "ja" => "ja",
            "ko" => "ko",
            _ => "zh-cn",
        };
        let found = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", &format!(":lang={tag}")]).output();
        if let Ok(out) = found {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut lines = text.lines();
            if let Some(bytes) = lines.next().and_then(|path| std::fs::read(path).ok()) {
                let mut font = egui::FontData::from_owned(bytes);
                font.index = lines.next().and_then(|i| i.parse().ok()).unwrap_or(0);
                fonts.push(font);
            }
        }
    }
    fonts
}

/// Set fonts and colours for a language; false when no font can draw it.
pub fn install(ctx: &egui::Context, language: &str) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("lato", &include_bytes!("../assets/Lato-Regular.ttf")[..]),
        ("lato-bold", &include_bytes!("../assets/Lato-Bold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes).into());
    }
    let mut fallbacks = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "lato".into());
    fallbacks.insert(0, "lato-bold".into());
    fonts.families.insert(FontFamily::Name("bold".into()), fallbacks);
    let system = cjk_fonts(language);
    let readable = !matches!(language, "zh" | "ja" | "ko") || !system.is_empty();
    for (i, font) in system.into_iter().enumerate() {
        let name = format!("cjk{i}");
        fonts.font_data.insert(name.clone(), font.into());
        for family in fonts.families.values_mut() {
            family.push(name.clone());
        }
    }
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|style| {
        use egui::TextStyle::*;
        style.text_styles = [
            (Small, regular(13.0)),
            (Body, regular(17.0)),
            (Button, regular(17.0)),
            (Heading, bold(24.0)),
            (Monospace, FontId::monospace(14.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.icon_width = 20.0;
        let v = &mut style.visuals;
        v.override_text_color = Some(TEXT);
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(20, 20, 42);
        v.faint_bg_color = Color32::from_rgb(38, 38, 74);
        v.selection.bg_fill = ACCENT_2;
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.hyperlink_color = ACCENT_EDGE;
        for (w, fill, edge) in [
            (&mut v.widgets.noninteractive, PANEL, BORDER),
            (&mut v.widgets.inactive, BUTTON, BORDER),
            (&mut v.widgets.hovered, SELECTED, ACCENT_EDGE),
            (&mut v.widgets.active, ACCENT_2, ACCENT_EDGE),
            (&mut v.widgets.open, SELECTED, BORDER),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0_f32, edge);
            w.corner_radius = 7.0.into();
        }
    });
    readable
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

fn rounded_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut points = Vec::new();
    for (centre, start) in corners {
        for i in 0..=8 {
            let a: f32 = (start + i as f32 * 11.25f32).to_radians();
            points.push(centre + r * vec2(a.cos(), a.sin()));
        }
    }
    points
}

/// A rounded rectangle shaded from `from` (top left) to `to` (bottom right).
pub fn gradient(p: &Painter, rect: Rect, radius: f32, from: Color32, to: Color32, edge: Color32) {
    let points = rounded_points(rect, radius);
    let color = |q: Pos2| mix(from, to, ((q.x - rect.left()) / rect.width() + (q.y - rect.top()) / rect.height()) / 2.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color(rect.center()));
    for q in &points {
        mesh.colored_vertex(*q, color(*q));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(points, Stroke::new(1.3_f32, edge)));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Search,
    Download,
    Refresh,
    Gear,
    Tools,
    Log,
    Play,
    Stop,
    Heart,
    HeartFull,
    Person,
    Disc,
    Close,
    Minimize,
    Maximize,
}

/// Draw a line icon that fits a square of side `size` centred on `c`.
pub fn icon(p: &Painter, which: Icon, c: Pos2, size: f32, color: Color32) {
    let u = size / 20.0;
    let s = Stroke::new((size / 11.0).max(1.4), color);
    let at = |x: f32, y: f32| c + vec2(x * u, y * u);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| {
        let pts = (0..=24)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 24.0).to_radians();
                at(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, s));
    };
    match which {
        Icon::Search => {
            p.circle_stroke(at(-2.0, -2.0), 6.5 * u, s);
            line(&[(3.0, 3.0), (8.5, 8.5)]);
        }
        Icon::Download => {
            line(&[(0.0, -9.0), (0.0, 3.0)]);
            line(&[(-5.0, -2.0), (0.0, 3.0), (5.0, -2.0)]);
            line(&[(-8.0, 8.0), (8.0, 8.0)]);
        }
        Icon::Refresh => {
            arc(0.0, 0.0, 8.0, 200.0, 330.0);
            line(&[(7.5, -9.0), (7.2, -3.8), (2.2, -4.2)]);
            arc(0.0, 0.0, 8.0, 20.0, 150.0);
            line(&[(-7.5, 9.0), (-7.2, 3.8), (-2.2, 4.2)]);
        }
        Icon::Gear => {
            let pts = (0..48)
                .map(|i| {
                    let a = (i as f32 * 7.5 - 7.5).to_radians();
                    let r = if i % 6 < 3 { 9.5 } else { 7.0 };
                    at(r * a.cos(), r * a.sin())
                })
                .collect();
            p.add(Shape::closed_line(pts, s));
            p.circle_stroke(c, 3.0 * u, s);
        }
        Icon::Tools => {
            line(&[(-4.0, -4.0), (8.0, 8.0)]);
            arc(-5.5, -5.5, 3.6, 90.0, 360.0);
            line(&[(-8.0, 8.0), (4.0, -4.0)]);
            line(&[(4.0, -4.0), (5.0, -8.0), (8.0, -9.0), (9.0, -8.0), (8.0, -5.0), (4.0, -4.0)]);
        }
        Icon::Log => {
            p.rect_stroke(Rect::from_min_max(at(-7.0, -9.0), at(7.0, 9.0)), 3.0 * u, s, egui::StrokeKind::Middle);
            line(&[(-3.0, -4.0), (3.0, -4.0)]);
            line(&[(-3.0, 0.0), (3.0, 0.0)]);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![at(-4.0, -7.0), at(7.0, 0.0), at(-4.0, 7.0)], color, Stroke::NONE));
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_min_max(at(-5.0, -5.0), at(5.0, 5.0)), 2.0 * u, color);
        }
        Icon::Heart | Icon::HeartFull => {
            let pts: Vec<Pos2> = (0..=48)
                .map(|i| {
                    let t = i as f32 / 48.0 * std::f32::consts::TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    at(x * 0.55, -y * 0.55 - 1.0)
                })
                .collect();
            if which == Icon::HeartFull {
                // the outline is not convex: fill it as a fan around a point inside
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(at(0.0, 0.0), color);
                pts.iter().for_each(|q| mesh.colored_vertex(*q, color));
                (0..48).for_each(|i| mesh.add_triangle(0, 1 + i, 2 + i));
                p.add(Shape::mesh(mesh));
            }
            p.add(Shape::line(pts, s));
        }
        Icon::Person => {
            p.circle_stroke(at(0.0, -4.5), 4.0 * u, s);
            arc(0.0, 9.0, 7.0, 180.0, 360.0);
            line(&[(-7.0, 9.0), (7.0, 9.0)]);
        }
        Icon::Disc => {
            p.circle_stroke(c, 8.5 * u, s);
            p.circle_stroke(c, 2.8 * u, s);
        }
        Icon::Close => {
            line(&[(-6.0, -6.0), (6.0, 6.0)]);
            line(&[(-6.0, 6.0), (6.0, -6.0)]);
        }
        Icon::Minimize => line(&[(-7.0, 0.0), (7.0, 0.0)]),
        Icon::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(13.0 * u)), 2.0 * u, s, egui::StrokeKind::Middle);
        }
    }
}

/// The five bars of the logo.
pub fn logo(p: &Painter, c: Pos2, color: Color32) {
    for (i, h) in [8.0, 20.0, 32.0, 22.0, 6.0].into_iter().enumerate() {
        let bar = Rect::from_center_size(c + vec2((i as f32 - 2.0) * 9.0, 0.0), vec2(5.0, h));
        p.rect_filled(bar, 2.5, mix(color, ACCENT_2, i as f32 / 4.0));
    }
}

fn ellipse(p: &Painter, c: Pos2, rx: f32, ry: f32, fill: Color32) {
    let pts = (0..64)
        .map(|i| {
            let a = i as f32 / 64.0 * std::f32::consts::TAU;
            c + vec2(rx * a.cos(), ry * a.sin())
        })
        .collect();
    p.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// The soft hills behind the top right corner.
pub fn waves(p: &Painter, window: Rect) {
    let (right, top) = (window.right(), window.top());
    // a smooth ridge through `knots` (x from the right edge, y from the top), fading out below
    let hill = |knots: &[(f32, f32)], base: f32, color: Color32| {
        let mut mesh = egui::Mesh::default();
        let fade = color.gamma_multiply(0.0);
        let mut columns = 0;
        for pair in knots.windows(2) {
            for step in 0..16 {
                let t = step as f32 / 16.0;
                let ease = t * t * (3.0 - 2.0 * t);
                let x = right - (pair[0].0 + (pair[1].0 - pair[0].0) * t);
                let y = top + pair[0].1 + (pair[1].1 - pair[0].1) * ease;
                // fade in from the left end so there is no hard edge
                let shown = ((knots[0].0 - (right - x)) / 220.0).clamp(0.0, 1.0);
                mesh.colored_vertex(pos2(x, y), color.gamma_multiply(shown));
                mesh.colored_vertex(pos2(x, top + base), fade);
                columns += 1;
            }
        }
        for i in 0..columns - 1u32 {
            mesh.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
            mesh.add_triangle(2 * i + 1, 2 * i + 3, 2 * i + 2);
        }
        p.add(Shape::mesh(mesh));
    };
    let violet = |a| Color32::from_rgba_unmultiplied(98, 72, 180, a);
    hill(&[(640.0, 235.0), (480.0, 175.0), (300.0, 56.0), (170.0, 72.0), (20.0, 135.0), (2.0, 130.0)], 330.0, violet(75));
    hill(&[(520.0, 300.0), (330.0, 262.0), (180.0, 285.0), (90.0, 230.0), (2.0, 215.0)], 345.0, violet(45));
}

/// The blob with headphones; `c` is the middle of its face.
pub fn mascot(p: &Painter, c: Pos2) {
    let band = |r: f32, width: f32, color: Color32| {
        let pts = (0..=32)
            .map(|i| {
                let a = (180.0 + i as f32 * 180.0 / 32.0).to_radians();
                c + vec2(r * a.cos(), 8.0 + r * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(width, color)));
    };
    ellipse(p, c + vec2(0.0, 18.0), 74.0, 56.0, Color32::from_rgb(150, 136, 236));
    ellipse(p, c + vec2(-4.0, 10.0), 68.0, 50.0, Color32::from_rgb(178, 166, 250));
    band(82.0, 13.0, Color32::from_rgb(124, 92, 220));
    band(85.0, 4.0, ACCENT_EDGE);
    for (side, x) in [(-1.0, -80.0), (1.0, 80.0)] {
        let cup = Rect::from_center_size(c + vec2(x, 26.0), vec2(36.0, 66.0));
        gradient(p, cup, 18.0, ACCENT, ACCENT_2, ACCENT_EDGE);
        ellipse(p, c + vec2(x - side * 15.0, 26.0), 9.0, 27.0, Color32::from_rgb(99, 78, 190));
    }
    let ink = Color32::from_rgb(36, 30, 78);
    ellipse(p, c + vec2(-26.0, 8.0), 7.5, 9.0, ink);
    ellipse(p, c + vec2(28.0, 12.0), 7.5, 9.0, ink);
    let smile = (0..=16)
        .map(|i| {
            let a = (25.0 + i as f32 * 130.0 / 16.0).to_radians();
            c + vec2(1.0 + 17.0 * a.cos(), 16.0 + 13.0 * a.sin())
        })
        .collect();
    p.add(Shape::line(smile, Stroke::new(5.0_f32, ink)));
    let note = |o: Pos2| {
        let color = Color32::from_rgb(150, 112, 240);
        let s = Stroke::new(5.0_f32, color);
        ellipse(p, o + vec2(0.0, 30.0), 8.0, 6.5, color);
        ellipse(p, o + vec2(24.0, 25.0), 8.0, 6.5, color);
        p.line_segment([o + vec2(6.0, 30.0), o + vec2(9.0, 3.0)], s);
        p.line_segment([o + vec2(30.0, 25.0), o + vec2(33.0, -2.0)], s);
        p.line_segment([o + vec2(9.0, 4.0), o + vec2(33.0, -1.0)], Stroke::new(8.0_f32, color));
    };
    note(c + vec2(-140.0, -52.0));
    note(c + vec2(118.0, 12.0));
}

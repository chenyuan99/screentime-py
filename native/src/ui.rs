use crate::{apps::Catalog, icons::Icons};
use chrono::Local;
#[cfg(target_os = "linux")]
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{prelude::*, *};
use screen_time::{Report, Row};
use std::{path::PathBuf, time::Duration};

const BG: u32 = 0x222737;
const CARD: u32 = 0x292f40;
const TRACK: u32 = 0x394156;
const TEXT: u32 = 0xf6f6ff;
const SUB: u32 = 0xb7bfd5;
const COLORS: [u32; 6] = [0xbca5ff, 0x8bcaff, 0x79d6c2, 0xffb288, 0xf29cc0, 0x9faaff];
const LILAC: u32 = 0xc6b7ff;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Dashboard,
    Card,
    Slot { top: u32, right: u32, scale: f32 },
    Frames,
}

// The host supplies its logical zoom independently of Wayland output scaling.
fn unit(value: f32) -> Rems {
    rems(value / 16.)
}

fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn text(s: impl Into<SharedString>, n: f32, color: u32) -> Div {
    div()
        .text_size(unit(n))
        .line_height(unit(n + 5.))
        .text_color(rgb(color))
        .child(s.into())
}
fn bold(s: impl Into<SharedString>, n: f32, color: u32) -> Div {
    text(s, n, color).font_weight(FontWeight::BOLD)
}
fn duration(ms: i64, compact: bool) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, s / 60 % 60)
    } else if compact && s >= 60 {
        format!("{} min", s / 60)
    } else if s >= 60 {
        format!("{}m {}s", s / 60, s % 60)
    } else if ms > 0 && ms < 1000 {
        "<1s".into()
    } else {
        format!("{s}s")
    }
}
fn meter(ms: i64, total: i64, tint: u32, height: f32) -> Div {
    div()
        .w_full()
        .h(unit(height))
        .rounded(unit(4.))
        .bg(rgb(TRACK))
        .child(
            div()
                .h_full()
                .rounded(unit(4.))
                .bg(rgb(tint))
                .min_w(unit(if ms > 0 { 2. } else { 0. }))
                .w(relative(ms as f32 / total.max(1) as f32)),
        )
}

struct View {
    root: PathBuf,
    data: Option<Report>,
    icons: Icons,
    failed: bool,
    page: usize,
    day: usize,
    compact: bool,
    managed: bool,
    stayfocusd: bool,
    query: String,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    test_frame: Option<usize>,
}
impl View {
    fn new(
        root: PathBuf,
        mode: Mode,
        day: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let compact = mode != Mode::Dashboard;
        let bench = mode == Mode::Frames;
        let focus = cx.focus_handle();
        if !compact {
            window.focus(&focus, cx);
        }
        window.set_window_title("Screen Time");
        let mut this = Self {
            root,
            data: None,
            icons: Icons::default(),
            failed: false,
            page: 0,
            day,
            compact,
            managed: matches!(mode, Mode::Slot { .. }),
            stayfocusd: !compact && crate::chrome::has_stayfocusd(),
            query: String::new(),
            focus,
            scroll: UniformListScrollHandle::new(),
            test_frame: bench.then_some(0),
        };
        this.refresh(cx);
        if !bench {
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(30))
                        .await;
                    if weak.update(cx, |v, cx| v.refresh(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        this
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let path = self.root.clone();
        let compact = self.compact;
        let pending = cx.background_executor().spawn(async move {
            screen_time::report(&path, Local::now()).map(|mut r| {
                let apps = Catalog::load(&r);
                apps.apply(&mut r);
                let icons = Icons::load(&r, &apps, compact);
                (r, icons)
            })
        });
        cx.spawn(async move |weak, cx| {
            let result = pending.await;
            let _ = weak.update(cx, |view, cx| {
                view.failed = result.is_err();
                if let Ok((r, icons)) = result {
                    view.data = Some(r);
                    view.icons = icons;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn tabs(&self, labels: Vec<String>, selected: usize, cx: &mut Context<Self>) -> Div {
        let compact = self.compact;
        row().gap(unit(4.)).when(!compact, |r| r.w_full()).children(
            labels.into_iter().enumerate().map(|(i, label)| {
                let active = i == selected;
                row()
                    .id(("tab", i))
                    .justify_center()
                    .h(unit(if compact { 27. } else { 33. }))
                    .when(compact, |s| s.w(unit(55.)))
                    .when(!compact, |s| s.flex_1())
                    .rounded(unit(if compact { 14. } else { 10. }))
                    .cursor_pointer()
                    .when(active, |s| s.bg(rgb(LILAC)))
                    .when(!active, |s| {
                        s.when(!compact, |s| s.bg(rgb(0x343b50)))
                            .hover(|s| s.bg(rgb(0x444d65)))
                    })
                    .child(bold(
                        label,
                        if compact { 12. } else { 13. },
                        if active { BG } else { SUB },
                    ))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if compact {
                            view.page = i;
                        } else {
                            view.day = i;
                            view.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        }
                        cx.notify();
                    }))
            }),
        )
    }
    fn chart(&self, r: &Report, hourly: bool) -> Div {
        let values: Vec<i64> = if hourly {
            r.hours.to_vec()
        } else {
            r.days[..7].iter().map(|d| d.total).collect()
        };
        let peak = values
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .max(if hourly { 3600000 } else { 1 });
        let current = if hourly {
            r.hour
        } else if self.compact || self.day == 7 {
            6
        } else {
            self.day
        };
        let height = if self.compact { 42. } else { 60. };
        let labels: Vec<String> = if hourly {
            ["12 AM", "6 AM", "12 PM", "6 PM"]
                .map(String::from)
                .to_vec()
        } else {
            r.days[..7].iter().map(|d| d.day.clone()).collect()
        };
        col()
            .gap(unit(4.))
            .child(row().gap(unit(if hourly { 4. } else { 9. })).children(
                values.into_iter().enumerate().map(|(i, ms)| {
                    col()
                        .flex_1()
                        .h(unit(height))
                        .justify_end()
                        .rounded(unit(4.))
                        .bg(rgb(0x373e54))
                        .child(
                            div()
                                .w_full()
                                .rounded(unit(4.))
                                .h(unit(if ms == 0 {
                                    0.
                                } else {
                                    (height * ms as f32 / peak as f32).max(3.)
                                }))
                                .bg(rgb(if i == current { COLORS[1] } else { COLORS[0] })),
                        )
                }),
            ))
            .child(row().children(labels.into_iter().map(|label| {
                text(label, 11., SUB)
                    .flex_1()
                    .when(!hourly, |s| s.text_center())
            })))
    }
    fn open(&self, window: &Window, cx: &mut App) {
        for handle in cx.windows() {
            if handle.window_id() != window.window_handle().window_id()
                && handle.update(cx, |_, w, _| w.activate_window()).is_ok()
            {
                return;
            }
        }
        show(
            cx,
            self.root.clone(),
            Mode::Dashboard,
            if self.page == 2 { 7 } else { 6 },
        );
    }
    fn card(&self, cx: &mut Context<Self>) -> Div {
        let tabs = self.tabs(
            ["Today", "Top", "Week"].map(String::from).to_vec(),
            self.page,
            cx,
        );
        let mut body = col().flex_1().justify_center();
        if self.failed {
            body = body.child(text("Cannot read local history", 14., SUB));
        } else if let Some(data) = &self.data {
            let period = &data.days[if self.page == 2 { 7 } else { 6 }];
            if self.page == 1 {
                body = body
                    .gap(unit(6.))
                    .children(period.activity.iter().take(3).enumerate().map(|(i, r)| {
                        col()
                            .gap(unit(3.))
                            .child(
                                row()
                                    .justify_between()
                                    .when_some(self.icons.get(r), |s, image| {
                                        s.child(img(image).size(unit(16.)).mr(unit(6.)).flex_none())
                                    })
                                    .child(text(r.name.clone(), 13., TEXT).flex_1().truncate())
                                    .child(text(duration(r.ms, true), 13., SUB)),
                            )
                            .child(meter(r.ms, period.total, COLORS[i], 4.))
                    }))
                    .when(period.activity.is_empty(), |s| {
                        s.child(text("Waiting for activity", 14., SUB))
                    });
            } else {
                body = body
                    .gap(unit(5.))
                    .child(
                        row()
                            .justify_between()
                            .child(bold(duration(period.total, true), 22., TEXT))
                            .child(text(
                                if self.page == 2 {
                                    "Last 7 days"
                                } else {
                                    "Today"
                                },
                                13.,
                                SUB,
                            )),
                    )
                    .child(self.chart(data, self.page == 0));
            }
        } else {
            body = body.child(text("Loading…", 14., SUB));
        }
        col()
            .size_full()
            .bg(rgb(CARD))
            .when(!self.managed, |s| {
                s.on_mouse_down(MouseButton::Right, |_, window, _| window.remove_window())
            })
            .rounded(unit(21.))
            .border_1()
            .border_color(rgb(0x414b5f))
            .px(unit(16.))
            .pt(unit(8.))
            .pb(unit(6.))
            .child(
                row()
                    .justify_between()
                    .child(
                        bold("Screen Time  ›", 16., LILAC)
                            .id("open")
                            .cursor_pointer()
                            .on_click(cx.listener(|v, _, w, cx| v.open(w, cx))),
                    )
                    .child(tabs),
            )
            .child(
                body.id("body")
                    .cursor_pointer()
                    .on_click(cx.listener(|v, _, w, cx| v.open(w, cx))),
            )
    }
    fn entry(&self, r: &Row, rank: usize, total: i64) -> Div {
        let tint = COLORS.get(rank).copied().unwrap_or(0x96a1bb);
        let pct = r.ms as f64 / total.max(1) as f64 * 100.;
        let share = if pct < 1. {
            "<1%".into()
        } else {
            format!("{pct:.0}%")
        };
        let mut icon = row()
            .size(px(36.))
            .flex_none()
            .rounded(px(10.))
            .bg(rgb(0x363e53))
            .justify_center();
        icon = if let Some(image) = self.icons.get(r) {
            icon.child(img(image).size(px(28.)))
        } else {
            let letter = if r.id == "music.youtube.com" {
                "♪".into()
            } else {
                r.name.chars().take(1).collect::<String>().to_uppercase()
            };
            icon.child(bold(letter, 17., tint))
        };
        row()
            .w_full()
            .h(px(56.))
            .gap(px(12.))
            .child(icon)
            .child(
                col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(10.))
                            .child(bold(r.name.clone(), 14., TEXT).truncate())
                            .when(r.site, |s| {
                                s.child(text(r.id.clone(), 12., SUB).truncate().flex_1())
                            }),
                    )
                    .child(meter(r.ms, total, tint, 6.)),
            )
            .child(
                col()
                    .w(px(83.))
                    .flex_none()
                    .items_end()
                    .gap(px(2.))
                    .child(text(duration(r.ms, false), 14., TEXT))
                    .child(text(share, 12., SUB)),
            )
    }
    fn shortcut(label: &'static str, profile: bool) -> impl IntoElement {
        text(label, 12., LILAC).id(label).cursor_pointer()
            .hover(|s|s.text_color(rgb(TEXT)))
            .on_click(move |_,_,cx| {
                cx.background_executor().spawn(async move {
                    if !matches!(crate::chrome::shortcut(profile).status(),Ok(status) if status.success()){
                        eprintln!("Could not open StayFocusd in Chrome");
                    }
                }).detach();
            })
    }
    fn details(&self, cx: &mut Context<Self>) -> Div {
        let mut panel = col()
            .size_full()
            .max_w(px(820.))
            .p(px(23.))
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(bold("Screen Time", 22., TEXT))
                    .child(
                        row()
                            .gap(px(16.))
                            .when(self.stayfocusd && !self.failed, |r| {
                                r.child(Self::shortcut("StayFocusd ↗", false))
                                    .child(Self::shortcut("Profile ↗", true))
                            })
                            .when(!self.stayfocusd || self.failed, |r| {
                                r.child(text(
                                    if self.failed {
                                        "Update failed"
                                    } else {
                                        "On this device"
                                    },
                                    12.,
                                    SUB,
                                ))
                            })
                            .child(
                                bold("×", 19., TEXT)
                                    .id("close")
                                    .w(px(32.))
                                    .text_center()
                                    .rounded(px(8.))
                                    .bg(rgb(TRACK))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x535c74)))
                                    .on_click(|_, window, _| window.remove_window()),
                            ),
                    ),
            );
        let Some(data) = &self.data else {
            return panel.child(text(
                if self.failed {
                    "Cannot read local history"
                } else {
                    "Loading…"
                },
                14.,
                SUB,
            ));
        };
        let p = &data.days[self.day];
        let mut labels: Vec<_> = data.days.iter().map(|p| p.day.clone()).collect();
        labels[6] = "Today".into();
        let sites = p.activity.iter().filter(|r| r.site).count();
        let apps = p.activity.len() - sites;
        let count = format!(
            "{} app{}  ·  {} website{}",
            apps,
            if apps == 1 { "" } else { "s" },
            sites,
            if sites == 1 { "" } else { "s" }
        );
        panel = panel
            .child(self.tabs(labels, self.day, cx))
            .child(
                row()
                    .justify_between()
                    .items_end()
                    .child(col().child(text(p.title.clone(), 13., SUB)).child(bold(
                        duration(p.total, false),
                        29.,
                        TEXT,
                    )))
                    .child(text(count, 13., SUB)),
            )
            .child(self.chart(data, self.day == 6))
            .child(text(
                if p.earlier > 0 {
                    format!("{} before app tracking began", duration(p.earlier, false))
                } else if self.day < 6 {
                    "The highlighted bar marks this day in the past week.".into()
                } else if sites > 0 {
                    "Website time is counted once within Chrome usage.".into()
                } else {
                    "Ranked by time in focus".into()
                },
                12.,
                SUB,
            ));
        let q = self.query.to_lowercase();
        let indices: Vec<_> = p
            .activity
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.id.to_lowercase().contains(&q)
                    || r.domains.iter().any(|d| d.contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        let empty = q.is_empty();
        panel = panel.child(
            row()
                .h(px(36.))
                .px(px(12.))
                .flex_none()
                .rounded(px(9.))
                .bg(rgb(0x303749))
                .border_1()
                .border_color(rgb(if empty { 0x424b62 } else { LILAC }))
                .child(
                    text(
                        if empty {
                            "Type to search apps and websites".into()
                        } else {
                            self.query.clone()
                        },
                        14.,
                        if empty { SUB } else { TEXT },
                    )
                    .truncate()
                    .flex_1(),
                )
                .when(!empty, |s| {
                    s.child(
                        text("Clear", 13., LILAC)
                            .id("clear")
                            .cursor_pointer()
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.query.clear();
                                v.scroll.scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            })),
                    )
                }),
        );
        if indices.is_empty() {
            return panel.child(
                text(
                    if empty {
                        "No activity recorded for this period"
                    } else {
                        "No matches"
                    },
                    14.,
                    SUB,
                )
                .text_center(),
            );
        }
        panel.child(
            uniform_list(
                "activity",
                indices.len(),
                cx.processor(move |view, range: std::ops::Range<usize>, _, _| {
                    let Some(data) = &view.data else {
                        return vec![];
                    };
                    let p = &data.days[view.day];
                    range
                        .filter_map(|i| {
                            let rank = indices[i];
                            Some(view.entry(p.activity.get(rank)?, rank, p.total))
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h(px(0.)),
        )
    }
}
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(n) = self.test_frame {
            if self.failed {
                eprintln!("FRAME_ERROR");
                cx.quit();
            }
            if self.data.is_some() {
                if n == 0 {
                    eprintln!("DATA_READY");
                }
                self.page = n % 3;
                let weak = cx.weak_entity();
                window.on_next_frame(move |_, cx| {
                    if n >= 100 {
                        eprintln!("FRAMES_DONE");
                        cx.quit();
                        return;
                    }
                    let _ = weak.update(cx, |v, cx| {
                        v.test_frame = Some(n + 1);
                        cx.notify();
                    });
                });
            }
        }
        let container = row()
            .size_full()
            .justify_center()
            .font_family("Noto Sans")
            .text_color(rgb(TEXT));
        if self.compact {
            return container.child(self.card(cx)).into_any_element();
        }
        container
            .bg(rgb(BG))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if key.modifiers.control || key.modifiers.platform || key.modifiers.alt {
                    return;
                }
                match key.key.as_str() {
                    "escape" if view.query.is_empty() => window.remove_window(),
                    "escape" => view.query.clear(),
                    "backspace" => {
                        view.query.pop();
                    }
                    "left" => view.day = view.day.saturating_sub(1),
                    "right" => view.day = (view.day + 1).min(7),
                    "space" => view.query.push(' '),
                    _ => {
                        if let Some(ch) = &key.key_char
                            && view.query.len() < 128
                            && !ch.chars().any(char::is_control)
                        {
                            view.query.push_str(ch);
                        }
                    }
                }
                view.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }))
            .child(self.details(cx))
            .into_any_element()
    }
}
fn show(cx: &mut App, root: PathBuf, mode: Mode, day: usize) {
    let compact = mode != Mode::Dashboard;
    let bench = mode == Mode::Frames;
    let zoom = if let Mode::Slot { scale, .. } = mode {
        scale
    } else {
        1.
    };
    let dims = if compact {
        size(px((368. * zoom).ceil()), px((148. * zoom).round()))
    } else {
        size(px(620.), px(730.))
    };
    let mut options = WindowOptions {
        app_id: Some("screentime-gpui".to_string()),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, dims, cx))),
        window_min_size: Some(if compact {
            dims
        } else {
            size(px(475.), px(460.))
        }),
        titlebar: None,
        focus: !compact,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    if compact {
        // A bottom-layer card never gets keyboard focus. Draw on demand without
        // the normal inactive-window cap, retaining power and thermal limits.
        options.inactive_frame_interval = None;
        options.window_background = WindowBackgroundAppearance::Transparent;
        let (anchor, margins, zone) = match mode {
            Mode::Slot { top, right, .. } => (
                Anchor::TOP | Anchor::RIGHT,
                (px(top as f32), px(right as f32), px(0.), px(0.)),
                Some(px(-1.)),
            ),
            _ => (
                Anchor::TOP | Anchor::LEFT,
                (px(54.), px(0.), px(0.), px(22.)),
                None,
            ),
        };
        options.kind = WindowKind::LayerShell(LayerShellOptions {
            namespace: "screentime-gpui".into(),
            layer: if bench { Layer::Overlay } else { Layer::Bottom },
            anchor,
            margin: Some(margins),
            exclusive_zone: zone,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        });
    }
    let task = cx.open_window(options, move |window, cx| {
        window.set_rem_size(px(16. * zoom));
        cx.new(|cx| View::new(root, mode, day, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(e) = task.await {
            eprintln!("Could not open Screen Time: {e:#}");
            cx.update(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            });
        }
    })
    .detach();
}
pub fn run(root: PathBuf, mode: Mode) {
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        show(cx, root, mode, 6);
    });
}

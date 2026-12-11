use gpui_kit::component::{
    Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    theme::{Theme, ThemeMode},
};
use gpui_kit::{prelude::*, *};
use std::{borrow::Cow, cell::RefCell};
use wasm_bindgen::prelude::wasm_bindgen;
thread_local! {static APP:RefCell<Option<ApplicationHandle>>=const{RefCell::new(None)};}
const FONT: &str = "IBM Plex Sans Thai";
const WHITE: u32 = 0xf4f5fc;
const MUTED: u32 = 0xa2a6b7;
const HAIR: u32 = 0x292b35;
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn label(text: impl Into<SharedString>, size: f32, ink: u32) -> Div {
    div()
        .flex_none()
        .text_size(px(size))
        .line_height(px(size * 1.48))
        .text_color(rgb(ink))
        .child(text.into())
}
fn bold(text: &'static str, size: f32, ink: u32) -> Div {
    label(text, size, ink).font_weight(FontWeight::SEMIBOLD)
}
fn tint(b: bool) -> u32 {
    if b { 0x7de4bb } else { 0xa8acff }
}
fn symbol(w: f32, h: f32, b: bool, hero: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |rect, _, window, _| {
            let point_at = |x: f32, y: f32| rect.origin + point(px(x * w), px(y * h));
            if hero {
                for j in 0..if b { 12 } else { 25 } {
                    let n = j as f32;
                    let mut p = PathBuilder::stroke(px(1.));
                    if b {
                        p.move_to(point_at(0.02, 0.07 + n * 0.076));
                        p.line_to(point_at(0.98, 0.07 + n * 0.076));
                    } else {
                        p.move_to(point_at(0.005, 0.38 + n * 0.016));
                        p.cubic_bezier_to(
                            point_at(0.995, 0.18 + n * 0.014),
                            point_at(0.5, 1.12 - n * 0.008),
                            point_at(0.74, 0.92 - n * 0.032),
                        );
                    }
                    if let Ok(path) = p.build() {
                        window.paint_path(path, rgb(if b { 0x14231e } else { 0x22244a }));
                    }
                }
            }
            if b {
                let pattern = [
                    "000000000000003",
                    "000000000000033",
                    "000000000003330",
                    "000000000033330",
                    "000000003333300",
                    "000000033333000",
                    "033000233220000",
                    "003302222200000",
                    "000332222000000",
                    "003301100000000",
                    "033011000000000",
                    "000000000000000",
                ];
                for (y, line) in pattern.iter().enumerate() {
                    for (x, c) in line.as_bytes().iter().enumerate() {
                        if *c == b'0' {
                            continue;
                        }
                        let k = if hero { 0.78 } else { 1. };
                        let start = (1. - k) * 0.5;
                        let origin =
                            point_at(start + k * x as f32 / 15., start + k * y as f32 / 12.);
                        let side = (w / 15.).min(h / 12.) * k * 0.89;
                        let ink = match c {
                            b'1' => 0x206b55,
                            b'2' => 0x43c998,
                            _ => 0x93f5cd,
                        };
                        window.paint_quad(fill(
                            Bounds {
                                origin,
                                size: size(px(side), px(side)),
                            },
                            rgb(ink),
                        ));
                    }
                }
            } else {
                let shape = |x: f32, y: f32| {
                    if hero {
                        point_at(0.13 + 0.76 * x, 0.12 + 0.68 * y)
                    } else {
                        point_at(x, y)
                    }
                };
                for (vertices, from, to) in [
                    (
                        [(0.01, 0.36), (0.99, 0.04), (0.36, 0.59)],
                        0x7c84fd,
                        0xe5eeff,
                    ),
                    (
                        [(0.36, 0.59), (0.99, 0.04), (0.26, 0.98)],
                        0x4140ae,
                        0xbcc8ff,
                    ),
                    (
                        [(0.45, 0.65), (0.99, 0.04), (0.69, 0.87)],
                        0x6266e7,
                        0xd2eaff,
                    ),
                    (
                        [(0.26, 0.98), (0.45, 0.65), (0.55, 0.74)],
                        0x4345b2,
                        0x9ca8ff,
                    ),
                ] {
                    let mut p = PathBuilder::fill();
                    p.add_polygon(&vertices.map(|(x, y)| shape(x, y)), true);
                    if let Ok(path) = p.build() {
                        window.paint_path(
                            path,
                            linear_gradient(
                                27.,
                                linear_color_stop(rgb(from), 0.),
                                linear_color_stop(rgb(to), 1.),
                            ),
                        );
                    }
                }
            }
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                if let Some(body) = doc.body() {
                    let _ = body.set_attribute("data-frame", "yes");
                }
            }
        },
    )
    .w(px(w))
    .h(px(h))
    .flex_none()
}
struct View {
    b: bool,
    pair: bool,
    code: Entity<InputState>,
    feedback: bool,
}
impl View {
    fn pair_form(&self, mobile: bool, cx: &mut Context<Self>) -> Div {
        let b = self.b;
        let action = Button::new("authorize")
            .primary()
            .bg(rgb(tint(b)))
            .text_color(rgb(0x090b12))
            .font_weight(FontWeight::SEMIBOLD)
            .w_full()
            .with_size(px(48.))
            .h(px(48.))
            .rounded(px(10.))
            .cursor_pointer()
            .label("อนุญาตและกลับไปยัง Claude")
            .on_click(cx.listener(|view, _, _, cx| {
                view.feedback = true;
                cx.notify();
            }));
        let msg = if self.feedback {
            if self.code.read(cx).value().is_empty() {
                "กรอกรหัสทดสอบในช่องด้านบน"
            } else {
                "ตัวอย่างเท่านั้น ไม่มีการส่งรหัส"
            }
        } else {
            "ใช้ได้ครั้งเดียวภายใน 5 นาที ห้ามส่งรหัสในแชต"
        };
        col()
            .gap(px(12.))
            .w_full()
            .child(bold(
                "เชื่อมต่อกับ Claude",
                if mobile { 28. } else { 34. },
                WHITE,
            ))
            .child(label(
                "Claude จะอ่านไฟล์ แก้ไขไฟล์ และรันคำสั่งตามสิทธิ์ของบัญชีที่เปิด Termwing ได้",
                15.,
                MUTED,
            ))
            .child(
                row()
                    .p(px(13.))
                    .gap(px(10.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(HAIR))
                    .bg(rgb(0x0c0e12))
                    .child(label("$", 16., tint(b)))
                    .child(label("termwing pair", 16., WHITE)),
            )
            .child(label("รันคำสั่งนี้บนเครื่องของคุณ แล้ววางรหัสด้านล่าง", 14., MUTED))
            .child(Input::new(&self.code).large().min_h(px(48.)))
            .child(label(msg, 13., if self.feedback { tint(b) } else { MUTED }))
            .child(action)
            .child(
                row()
                    .justify_center()
                    .child(label("ปลายทาง  claude.ai", 13., MUTED)),
            )
    }
    fn home(&self, mobile: bool, cx: &mut Context<Self>) -> Div {
        let b = self.b;
        let title = if mobile {
            35.
        } else if b {
            48.
        } else {
            56.
        };
        let cta = Button::new("pair")
            .primary()
            .bg(rgb(tint(b)))
            .text_color(rgb(0x090b12))
            .font_weight(FontWeight::SEMIBOLD)
            .with_size(px(48.))
            .h(px(48.))
            .rounded(px(10.))
            .cursor_pointer()
            .w(px(if mobile { 172. } else { 186. }))
            .label("เชื่อมต่อกับ Claude")
            .on_click(cx.listener(|view, _, _, cx| {
                view.pair = true;
                cx.notify();
            }));
        let git = Button::new("git")
            .ghost()
            .with_size(px(48.))
            .h(px(48.))
            .rounded(px(10.))
            .cursor_pointer()
            .border_1()
            .border_color(rgb(HAIR))
            .w(px(124.))
            .label("ดูบน GitHub")
            .on_click(|_, _, _| {
                let _ = web_sys::window()
                    .unwrap()
                    .location()
                    .set_href("https://github.com/ATGFAIL/termwing");
            });
        let text = col()
            .gap(px(2.))
            .child(bold("เข้าถึงเครื่องของคุณ", title, WHITE))
            .child(bold("ผ่าน Claude", title, WHITE));
        col()
            .w_full()
            .gap(px(if mobile { 16. } else { 24. }))
            .child(text)
            .child(label(
                "ค้นหาไฟล์ แก้โค้ด และรันคำสั่งจากแชตเดียว ติดตั้ง Termwing บนเครื่อง Linux ที่คุณดูแลเอง",
                if mobile { 16. } else { 18. },
                MUTED,
            ))
            .child(row().gap(px(8.)).child(cta).child(git))
    }
}
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let b = self.b;
        let pair = self.pair;
        let width = f32::from(window.viewport_size().width);
        let height = f32::from(window.viewport_size().height);
        let mobile = width < 880.;
        let inner = (width - if mobile { 44. } else { 112. }).min(1110.);
        let logo = row()
            .gap(px(10.))
            .child(symbol(31., 27., b, false))
            .child(bold("Termwing", 22., WHITE));
        let header = row().w_full().justify_between().child(logo).child(label(
            if pair { "OAuth" } else { "Linux   /   v0.1.0" },
            14.,
            MUTED,
        ));
        let w = if mobile {
            inner.min(455.)
        } else if pair {
            397.
        } else {
            (inner * 0.50).min(528.)
        };
        let content = if pair {
            self.pair_form(mobile, cx)
        } else {
            self.home(mobile, cx)
        };
        let hero_w = if mobile {
            if pair { 126. } else { inner.min(300.) }
        } else {
            (inner * 0.45).min(492.)
        };
        let hero_h = if mobile && pair { 78. } else { hero_w * 0.8 };
        let mut hero = col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(symbol(hero_w, hero_h, b, true));
        if b && !mobile {
            hero = hero.child(
                row()
                    .gap(px(10.))
                    .child(label("$", 17., tint(b)))
                    .child(label(
                        if pair {
                            "termwing pair"
                        } else {
                            "termwing serve"
                        },
                        17.,
                        WHITE,
                    )),
            )
        }
        let content = col().w(px(w)).child(content);
        let layout = if mobile {
            col()
                .items_center()
                .gap(px(if pair { 12. } else { 21. }))
                .when(height > 790. || !pair, |d| d.child(hero))
                .child(content)
        } else if b {
            row().w_full().justify_between().child(hero).child(content)
        } else {
            row().w_full().justify_between().child(content).child(hero)
        };
        let footer = row()
            .w_full()
            .justify_between()
            .border_t_1()
            .border_color(rgb(HAIR))
            .pt(px(19.))
            .child(label(
                if pair {
                    "Termwing   /   Claude"
                } else {
                    "Rust   /   Open Source"
                },
                13.,
                MUTED,
            ))
            .child(label(
                if pair {
                    "ตัวอย่างการจับคู่"
                } else {
                    "MIT License"
                },
                13.,
                MUTED,
            ));
        col()
            .size_full()
            .items_center()
            .bg(rgb(if b { 0x070a09 } else { 0x07080e }))
            .font_family(FONT)
            .child(
                col()
                    .w(px(inner))
                    .h_full()
                    .py(px(if mobile { 22. } else { 32. }))
                    .justify_between()
                    .child(header)
                    .child(layout)
                    .child(footer),
            )
    }
}
#[wasm_bindgen]
pub fn run(b: bool, pair: bool) {
    gpui_kit::platform::web_init();
    let app = gpui_kit::platform::single_threaded_web();
    let handle = app.run_embedded(move |cx| {
        gpui_kit::init(cx);
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../fonts/IBM.ttf").as_slice()),
                Cow::Borrowed(include_bytes!("../fonts/Regular.ttf").as_slice()),
                Cow::Borrowed(include_bytes!("../fonts/SemiBold.ttf").as_slice()),
                Cow::Borrowed(include_bytes!("../fonts/Bold.ttf").as_slice()),
            ])
            .unwrap();
        Theme::change(ThemeMode::Dark, None, cx);
        Theme::update(cx, |t| {
            t.font_family = FONT.into();
            t.mono_font_family = FONT.into();
            t.font_size = px(15.);
            t.colors.primary = rgb(tint(b)).into();
            t.colors.primary_hover = rgb(if b { 0x9af5d3 } else { 0xc2caff }).into();
            t.colors.primary_foreground = rgb(0x080c12).into();
        });
        gpui_kit::open_window(WindowOptions::default(), cx, move |w, cx| {
            let code = cx.new(|cx| InputState::new(w, cx).masked(true).placeholder("รหัสจับคู่"));
            cx.new(|_| View {
                b,
                pair,
                code,
                feedback: false,
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    APP.with(|a| *a.borrow_mut() = Some(handle));
}

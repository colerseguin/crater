use gpui::{
    App, AppContext, Bounds, Context, Element, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Pixels, Point, Render, ShapedLine, Style, Styled,
    TextAlign, TextRun, Window, WindowOptions, div, fill, point, relative, rgb, size,
};
use std::path::Path;

use crate::{command::KeyInput, document::Document};

const BACKGROUND_COLOR: u32 = 0x2d353b;
const TEXT_COLOR: u32 = 0xffffff;
const CURSOR_COLOR: u32 = 0xffffff;

struct EditorSurface {
    editor: Entity<Editor>,
}

struct LineState {
    lines: Vec<ShapedLine>,
    line_height: Pixels,
    cursor: Option<CursorLayout>,
}

struct CursorLayout {
    bounds: Bounds<Pixels>,
    text: Option<ShapedLine>,
}

impl CursorLayout {
    fn paint(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        window.paint_quad(fill(self.bounds, rgb(CURSOR_COLOR)));

        if let Some(text) = &self.text {
            paint_line(text, self.bounds.origin, line_height, window, cx);
        }
    }
}

fn paint_line(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(e) = line.paint(origin, line_height, TextAlign::Left, None, window, cx) {
        eprintln!("Failed to render line: {e}");
    }
}

impl IntoElement for EditorSurface {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for EditorSurface {
    type RequestLayoutState = ();
    type PrepaintState = LineState;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();

        let layout = window.request_layout(style, None, cx);

        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _child: &mut Self::RequestLayoutState,
        window: &mut gpui::Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let editor = self.editor.read(cx);
        let mut shaped_lines = Vec::<ShapedLine>::new();
        let doc_lines = editor.document.get_lines();

        let line_height: Pixels = window.line_height();
        let line_idx = editor.document.get_line_idx(editor.cursor);

        let text_system = window.text_system();
        let text_style = window.text_style();
        let font = text_style.font();
        let font_size = text_style.font_size.to_pixels(window.rem_size());

        let shape = |text: &str, color: u32| {
            let text_run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: rgb(color).into(),
                ..Default::default()
            };

            text_system.shape_line(text.to_string().into(), font_size, &[text_run], None)
        };

        let mut cursor_layout: Option<CursorLayout> = None;
        let space_width = shape(" ", TEXT_COLOR).width();

        for (idx, line) in doc_lines.iter().enumerate() {
            let text = line.trim_end_matches(['\n', '\r']);
            let shaped = shape(text, TEXT_COLOR);

            if idx == line_idx {
                let byte_idx = editor.document.get_byte_at_char(editor.cursor);
                let line_offset = editor.document.get_line_offset(byte_idx, line_idx);

                let x_pos = shaped.x_for_index(line_offset);
                let cursor_char = text[line_offset.min(text.len())..].chars().next();
                let width = match cursor_char {
                    Some(c) => shaped.x_for_index(line_offset + c.len_utf8()) - x_pos,
                    None => space_width,
                };

                cursor_layout = Some(CursorLayout {
                    bounds: Bounds {
                        origin: bounds.origin + point(x_pos, line_height * idx),
                        size: size(width, line_height),
                    },
                    text: cursor_char.map(|c| shape(&c.to_string(), BACKGROUND_COLOR)),
                });
            }

            shaped_lines.push(shaped);
        }

        LineState {
            lines: shaped_lines,
            line_height,
            cursor: cursor_layout,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        state: &mut Self::PrepaintState,
        window: &mut gpui::Window,
        cx: &mut App,
    ) {
        window.paint_quad(fill(bounds, rgb(BACKGROUND_COLOR)));

        for (idx, line) in state.lines.iter().enumerate() {
            let origin = point(bounds.origin.x, bounds.origin.y + state.line_height * idx);
            paint_line(line, origin, state.line_height, window, cx);
        }

        if let Some(cursor) = &state.cursor {
            cursor.paint(state.line_height, window, cx);
        }
    }
}

pub struct Editor {
    document: Document,
    cursor: usize,
    focus_handle: FocusHandle,
}

impl Editor {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let path = std::env::args()
            .nth(1)
            .expect("Failed to load path to file");
        let document = Document::open(Path::new(&path)).expect("Failed to load document");
        let focus_handle = cx.focus_handle();

        Self {
            document,
            cursor: 0,
            focus_handle,
        }
    }

    pub fn open_editor(cx: &mut App) {
        let window_options = WindowOptions {
            titlebar: None,
            window_bounds: None,
            app_id: Some("crater".into()),
            window_background: gpui::WindowBackgroundAppearance::Opaque,
            kind: gpui::WindowKind::Normal,
            display_id: None,
            ..Default::default()
        };

        cx.open_window(window_options, |window, cx| {
            let editor = cx.new(|cx| Editor::new(cx));
            let focus_handle = editor.read(cx).focus_handle.clone();
            window.focus(&focus_handle, cx);

            editor
        })
        .expect("failed to open window");
    }

    pub fn move_cursor_n_graphemes_left(&mut self, n: usize) {
        self.cursor = self.document.nth_prev_grapheme_boundary(self.cursor, n);
    }

    pub fn move_cursor_n_graphemes_right(&mut self, n: usize) {
        self.cursor = self.document.nth_next_grapheme_boundary(self.cursor, n);
    }
}

impl Render for Editor {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                let event = KeyInput::translate(ev);

                match event {
                    KeyInput::Character(str) => match str.as_str() {
                        "h" => {
                            this.move_cursor_n_graphemes_left(1);
                            cx.notify();
                        }
                        "l" => {
                            this.move_cursor_n_graphemes_right(1);
                            cx.notify();
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }))
            .size_full()
            .p_2()
            .bg(rgb(BACKGROUND_COLOR))
            .font_family("JetBrainsMono Nerd Font")
            .line_height(relative(1.5))
            .text_color(rgb(0x2d353b))
            .flex_col()
            .gap_y_1()
            .child(EditorSurface {
                editor: cx.entity().clone(),
            })
    }
}

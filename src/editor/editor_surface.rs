use gpui::{
    App, Bounds, Element, Entity, IntoElement, Pixels, Point, ShapedLine, Style, TextAlign,
    TextRun, Window, fill, point, px, relative, rgb, size,
};

use super::Mode;

use super::Editor;

pub struct EditorSurface {
    editor: Entity<Editor>,
}

impl EditorSurface {
    pub fn new(editor: Entity<Editor>) -> Self {
        Self { editor }
    }
}

pub struct LineState {
    lines: Vec<ShapedLine>,
    line_height: Pixels,
    cursor: Option<CursorLayout>,
    bg: u32,
}

struct CursorLayout {
    bounds: Bounds<Pixels>,
    text: Option<ShapedLine>,
    color: u32,
}

impl CursorLayout {
    fn paint(&self, line_height: Pixels, window: &mut Window, cx: &mut App) {
        window.paint_quad(fill(self.bounds, rgb(self.color)));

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
        style.flex_grow = 1.0;
        style.flex_shrink = 1.0;
        style.flex_basis = relative(1.0).into();
        style.min_size.height = px(0.0).into();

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
        let theme = editor.theme;
        let mut shaped_lines = Vec::<ShapedLine>::new();
        let doc_lines = editor.state.document.get_lines();

        let line_height: Pixels = window.line_height();
        let line_idx = editor.state.document.get_line_idx(editor.state.cursor);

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
        let space_width = match self.editor.read(cx).state.mode {
            Mode::Insert => px(2.0),
            _ => shape(" ", theme.text).width(),
        };

        for (idx, line) in doc_lines.iter().enumerate() {
            let text = line.trim_end_matches(['\n', '\r']);
            let shaped = shape(text, theme.text);

            if idx == line_idx {
                let byte_idx = editor.state.document.get_byte_at_char(editor.state.cursor);
                let line_offset = editor.state.document.get_line_offset(byte_idx, line_idx);

                let x_pos = shaped.x_for_index(line_offset);
                let cursor_char = text[line_offset.min(text.len())..].chars().next();
                let width = match cursor_char {
                    Some(c) => match self.editor.read(cx).state.mode {
                        Mode::Insert => px(2.0),
                        _ => shaped.x_for_index(line_offset + c.len_utf8()) - x_pos,
                    },
                    None => space_width,
                };

                let text: Option<ShapedLine> = match self.editor.read(cx).state.mode {
                    Mode::Insert => None,
                    _ => cursor_char.map(|c| shape(&c.to_string(), theme.cursor_text)),
                };

                cursor_layout = Some(CursorLayout {
                    bounds: Bounds {
                        origin: bounds.origin + point(x_pos, line_height * idx),
                        size: size(width, line_height),
                    },
                    text,
                    color: theme.cursor,
                });
            }

            shaped_lines.push(shaped);
        }

        LineState {
            lines: shaped_lines,
            line_height,
            cursor: cursor_layout,
            bg: theme.bg,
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
        window.paint_quad(fill(bounds, rgb(state.bg)));

        for (idx, line) in state.lines.iter().enumerate() {
            let origin = point(bounds.origin.x, bounds.origin.y + state.line_height * idx);
            paint_line(line, origin, state.line_height, window, cx);
        }

        if let Some(cursor) = &state.cursor {
            cursor.paint(state.line_height, window, cx);
        }
    }
}

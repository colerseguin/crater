use gpui::AppContext;
use gpui::{
    App, Bounds, ContentMask, Element, Entity, IntoElement, Pixels, Point, ShapedLine, Style,
    TextAlign, TextRun, Window, fill, point, px, relative, rgb, size,
};

use crate::ui::get_theme;

use super::Mode;

use super::Editor;

const SCROLL_OFF: f64 = 5.0;

const MIN_LINE_NUMBER_DIGITS: usize = 3;

fn line_number_label(line: usize, cursor_line: usize) -> usize {
    if line == cursor_line {
        line + 1
    } else {
        line.abs_diff(cursor_line)
    }
}

pub struct EditorSurface {
    editor: Entity<Editor>,
}

impl EditorSurface {
    pub fn new(editor: Entity<Editor>) -> Self {
        Self { editor }
    }

    pub fn request_y_offset(&mut self, cx: &mut App, visible_lines: f64, line_idx: f64) -> f64 {
        let offset = self.editor.read(cx).state.y_scroll;
        let total_lines = self.editor.read(cx).state.document.get_lines_len();
        let visible_lines = visible_lines.max(1.0);
        let scroll_off = SCROLL_OFF.min(((visible_lines - 1.0) / 2.0).floor());
        let target_top = offset + scroll_off;
        let target_bot = offset + visible_lines - 1.0 - scroll_off;

        let mut new_offset = offset;

        if line_idx < target_top {
            let diff = target_top - line_idx;

            new_offset = (new_offset - diff).max(0.0);
        } else if line_idx > target_bot {
            let diff = line_idx - target_bot;

            new_offset = (offset + diff).min(total_lines.saturating_sub(1) as f64);
        }

        if new_offset != offset {
            self.editor.update(cx, |editor, _| {
                editor.state.y_scroll = new_offset;
            });
        }

        new_offset
    }

    pub fn request_x_offset(
        &mut self,
        cx: &mut App,
        view_width: f64,
        cell_width: f64,
        cursor_x: f64,
    ) -> f64 {
        let offset = self.editor.read(cx).state.x_scroll;
        let max_margin = ((view_width - cell_width) / 2.0).max(0.0);
        let margin = (SCROLL_OFF * cell_width).min(max_margin);
        let target_left = offset + margin;
        let target_right = offset + view_width - cell_width - margin;

        let mut new_offset = offset;

        if cursor_x < target_left {
            let diff = target_left - cursor_x;

            new_offset = (offset - diff).max(0.0);
        } else if cursor_x > target_right {
            let diff = cursor_x - target_right;

            new_offset = offset + diff;
        }

        if new_offset != offset {
            self.editor.update(cx, |editor, _| {
                editor.state.x_scroll = new_offset;
            });
        }

        new_offset
    }
}

pub struct LineState {
    lines: Vec<ShapedLine>,
    line_height: Pixels,
    x_offset: Pixels,
    cursor: Option<CursorLayout>,
    line_numbers: Vec<ShapedLine>,
    text_bounds: Bounds<Pixels>,
    number_right: Pixels,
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
        let theme = get_theme();
        let mut shaped_lines = Vec::<ShapedLine>::new();

        let line_height: Pixels = window.line_height();
        let line_idx = self
            .editor
            .read(cx)
            .state
            .document
            .get_line_idx(self.editor.read(cx).state.cursor.head());

        let lines_in_view = bounds.size.height.to_f64() / line_height.to_f64();
        let y_offset = self.request_y_offset(cx, lines_in_view.floor(), line_idx as f64);
        let first_line = y_offset as usize;

        let text_system = window.text_system();
        let text_style = window.text_style();
        let font = text_style.font();
        let font_size = text_style.font_size.to_pixels(window.rem_size());

        let shape = |text: &str, color: u32, bg: Option<u32>| {
            let text_run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: rgb(color).into(),
                background_color: bg.map_or(None, |hex| Some(rgb(hex).into())),
                ..Default::default()
            };

            text_system.shape_line(text.to_string().into(), font_size, &[text_run], None)
        };

        let cell_width = shape(" ", theme.text, None).width();
        let total_lines = self.editor.read(cx).state.document.get_lines_len();
        let digits = total_lines.to_string().len().max(MIN_LINE_NUMBER_DIGITS);
        let number_right = cell_width * (digits + 1);
        let gutter_width = number_right + cell_width;
        let text_bounds = Bounds {
            origin: bounds.origin + point(gutter_width, px(0.0)),
            size: size(
                (bounds.size.width - gutter_width).max(px(0.0)),
                bounds.size.height,
            ),
        };

        let cursor_x = {
            let state = &self.editor.read(cx).state;
            let line = state
                .document
                .get_line(line_idx)
                .map(|line| line.to_string())
                .unwrap_or_default();
            let byte_idx = state.document.get_byte_at_char(state.cursor.head());
            let line_offset = state.document.get_line_offset(byte_idx, line_idx);

            shape(line.trim_end_matches(['\n', '\r']), theme.text, None).x_for_index(line_offset)
        };
        let x_offset = px(self.request_x_offset(
            cx,
            text_bounds.size.width.to_f64(),
            cell_width.to_f64(),
            cursor_x.to_f64(),
        ) as f32);

        let editor = self.editor.read(cx);
        let visible_lines = editor
            .state
            .document
            .get_line_range(first_line, lines_in_view.ceil() as usize);

        let mut cursor_layout: Option<CursorLayout> = None;
        let space_width = match self.editor.read(cx).state.mode {
            Mode::Insert => px(2.0),
            _ => shape(" ", theme.text, None).width(),
        };

        let mut line_numbers = Vec::with_capacity(visible_lines.len());

        for (idx, line) in visible_lines.iter().enumerate() {
            let text = line.trim_end_matches(['\n', '\r']);
            let shaped = shape(text, theme.text, None);

            let line = first_line + idx;
            let number_color = if line == line_idx {
                theme.line_number_active
            } else {
                theme.line_number
            };
            line_numbers.push(shape(
                &line_number_label(line, line_idx).to_string(),
                number_color,
                Some(theme.bg),
            ));

            if first_line + idx == line_idx {
                let byte_idx = editor
                    .state
                    .document
                    .get_byte_at_char(editor.state.cursor.head());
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
                    _ => cursor_char.map(|c| shape(&c.to_string(), theme.cursor_text, None)),
                };

                cursor_layout = Some(CursorLayout {
                    bounds: Bounds {
                        origin: text_bounds.origin + point(x_pos - x_offset, line_height * idx),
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
            x_offset,
            cursor: cursor_layout,
            line_numbers,
            text_bounds,
            number_right,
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
        let theme = get_theme();
        window.paint_quad(fill(bounds, rgb(theme.bg)));

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (idx, number) in state.line_numbers.iter().enumerate() {
                let x = state.number_right - number.width();
                let origin = bounds.origin + point(x, state.line_height * idx);
                paint_line(number, origin, state.line_height, window, cx);
            }
        });

        let text_bounds = state.text_bounds;
        window.with_content_mask(
            Some(ContentMask {
                bounds: text_bounds,
            }),
            |window| {
                for (idx, line) in state.lines.iter().enumerate() {
                    let origin =
                        text_bounds.origin + point(-state.x_offset, state.line_height * idx);
                    paint_line(line, origin, state.line_height, window, cx);
                }

                if let Some(cursor) = &state.cursor {
                    cursor.paint(state.line_height, window, cx);
                }
            },
        );
    }
}

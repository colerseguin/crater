use gpui::{
    App, Bounds, ContentMask, Context, Element, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Pixels, Point, Render, ShapedLine, Style, Styled,
    TextAlign, TextRun, Window, div, fill, point, px, relative, rgb, size,
};
use ropey::Rope;
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    input::key::{Key, KeyCode},
    ui::get_theme,
};

const CURSOR_WIDTH: Pixels = px(2.0);

pub struct TextInput {
    focus_handle: FocusHandle,
    val: Rope,
    cursor: usize,
    x_scroll: Pixels,
    decoration: Option<String>,
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, decoration: Option<String>) -> Self {
        let focus_handle = cx.focus_handle();

        Self {
            focus_handle,
            val: Rope::new(),
            cursor: 0,
            x_scroll: px(0.0),
            decoration,
        }
    }

    pub fn set_decoration(&mut self, decoration: String) {
        self.decoration = Some(decoration);
    }

    pub fn clear(&mut self) {
        self.val = Rope::new();
        self.cursor = 0;
        self.x_scroll = px(0.0);
    }

    pub fn get_val(&self) -> String {
        self.val.to_string()
    }

    fn insert(&mut self, val: char) {
        self.val.insert_char(self.cursor, val);
        self.cursor += 1;
    }

    fn delete(&mut self) {
        let start = self.prev_boundary();
        self.val.remove(start..self.cursor);
        self.cursor = start;
    }

    fn move_cursor_left(&mut self) {
        self.cursor = self.prev_boundary();
    }

    fn move_cursor_right(&mut self) {
        self.cursor = self.next_boundary();
    }

    fn prev_boundary(&self) -> usize {
        let before = self.val.slice(..self.cursor).to_string();
        let len = before
            .graphemes(true)
            .next_back()
            .map_or(0, |grapheme| grapheme.chars().count());

        self.cursor - len
    }

    fn next_boundary(&self) -> usize {
        let after = self.val.slice(self.cursor..).to_string();
        let len = after
            .graphemes(true)
            .next()
            .map_or(0, |grapheme| grapheme.chars().count());

        self.cursor + len
    }

    fn scroll_to_cursor(
        &mut self,
        cursor_x: Pixels,
        text_width: Pixels,
        view_width: Pixels,
    ) -> Pixels {
        let max_scroll = (text_width + CURSOR_WIDTH - view_width).max(px(0.0));
        let min_visible = cursor_x + CURSOR_WIDTH - view_width;

        self.x_scroll = self
            .x_scroll
            .min(max_scroll)
            .max(min_visible)
            .min(cursor_x)
            .max(px(0.0));

        self.x_scroll
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

pub struct TextKeyEvent(pub Key);

pub trait GetValue<T: 'static> {
    fn get_value(&self, cx: &mut Context<T>) -> String;
}

impl<T: 'static> GetValue<T> for Entity<TextInput> {
    fn get_value(&self, cx: &mut Context<T>) -> String {
        self.read(cx).get_val()
    }
}

impl Render for TextInput {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut gpui::prelude::Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                let key_event = Key::normalize(ev);

                match key_event.code {
                    KeyCode::Character(c) if !key_event.ctrl && !key_event.alt => {
                        this.insert(c);
                    }
                    KeyCode::Backspace => {
                        this.delete();
                    }
                    KeyCode::ArrowLeft => {
                        this.move_cursor_left();
                    }
                    KeyCode::ArrowRight => {
                        this.move_cursor_right();
                    }
                    _ => {}
                }

                cx.notify();
            }))
            .w_full()
            .child(TextInputSurface::new(cx.entity().clone()))
    }
}

struct TextInputLayout {
    decoration: ShapedLine,
    text: ShapedLine,
    text_bounds: Bounds<Pixels>,
    x_offset: Pixels,
    cursor: Option<Bounds<Pixels>>,
    line_height: Pixels,
}

fn paint_line(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(e) = line.paint(origin, line_height, TextAlign::Left, None, window, cx) {
        eprintln!("Failed to paint text input line: {e}");
    }
}

struct TextInputSurface {
    input_entity: Entity<TextInput>,
}

impl TextInputSurface {
    pub fn new(input_entity: Entity<TextInput>) -> Self {
        Self { input_entity }
    }
}

impl IntoElement for TextInputSurface {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextInputSurface {
    type RequestLayoutState = ();
    type PrepaintState = TextInputLayout;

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
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.min_size.height = window.line_height().into();

        let layout = window.request_layout(style, None, cx);

        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Self::PrepaintState {
        let theme = get_theme();
        let line_height = window.line_height();
        let text_style = window.text_style();
        let font = text_style.font();
        let font_size = text_style.font_size.to_pixels(window.rem_size());

        let input = self.input_entity.read(cx);
        let val = input.get_val();
        let cursor_byte = input.val.char_to_byte(input.cursor);
        let decoration = input.decoration.clone().unwrap_or_default();
        let focused = input.focus_handle.is_focused(window);

        let shape = |text: String| {
            let text_run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: rgb(theme.text).into(),
                ..Default::default()
            };

            window
                .text_system()
                .shape_line(text.into(), font_size, &[text_run], None)
        };

        let decoration = shape(decoration);
        let text = shape(val);

        let text_bounds = Bounds {
            origin: bounds.origin + point(decoration.width(), px(0.0)),
            size: size(
                (bounds.size.width - decoration.width()).max(px(0.0)),
                bounds.size.height,
            ),
        };

        let cursor_x = text.x_for_index(cursor_byte);
        let x_offset = self.input_entity.update(cx, |input, _| {
            input.scroll_to_cursor(cursor_x, text.width(), text_bounds.size.width)
        });

        let cursor = focused.then(|| Bounds {
            origin: text_bounds.origin + point(cursor_x - x_offset, px(0.0)),
            size: size(CURSOR_WIDTH, line_height),
        });

        TextInputLayout {
            decoration,
            text,
            text_bounds,
            x_offset,
            cursor,
            line_height,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        let line_height = prepaint.line_height;
        let text_bounds = prepaint.text_bounds;

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            paint_line(&prepaint.decoration, bounds.origin, line_height, window, cx);
        });

        window.with_content_mask(
            Some(ContentMask {
                bounds: text_bounds,
            }),
            |window| {
                let origin = text_bounds.origin - point(prepaint.x_offset, px(0.0));
                paint_line(&prepaint.text, origin, line_height, window, cx);

                if let Some(cursor) = prepaint.cursor {
                    window.paint_quad(fill(cursor, rgb(get_theme().cursor)));
                }
            },
        );
    }
}

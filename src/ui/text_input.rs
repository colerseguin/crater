use gpui::{
    ContentMask, Context, Element, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Pixels, Render, ShapedLine, Style, Styled, TextRun, div, relative, rgb,
};
use ropey::Rope;

use crate::ui::get_theme;

pub trait OnSubmit {
    fn on_submit(&mut self, val: &str) -> ();
}

trait GetValue {
    fn val(&self) -> String;
}

pub struct TextInput<T: 'static + OnSubmit> {
    parent_entity: Entity<T>,
    focus_handle: FocusHandle,
    val: Rope,
}

impl<T: 'static + OnSubmit> TextInput<T> {
    pub fn new(cx: &mut Context<Self>, parent_entity: Entity<T>, val: String) -> Self {
        let val = Rope::from_str(val.as_str());
        let focus_handle = cx.focus_handle();

        Self {
            parent_entity,
            focus_handle,
            val,
        }
    }

    fn get_val(&self) -> String {
        self.val.to_string().clone()
    }
}

impl<T: 'static + OnSubmit> GetValue for TextInput<T> {
    fn val(&self) -> String {
        self.get_val()
    }
}

impl<T: 'static + OnSubmit> Focusable for TextInput<T> {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<T: 'static + OnSubmit> Render for TextInput<T> {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut gpui::prelude::Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .w_full()
            .child(TextInputSurface::new(cx.entity().clone()))
    }
}

struct TextInputSurface<T: 'static + GetValue> {
    input_entity: Entity<T>,
}

impl<T: 'static + GetValue> TextInputSurface<T> {
    pub fn new(input_entity: Entity<T>) -> Self {
        Self { input_entity }
    }
}

impl<T: 'static + GetValue> IntoElement for TextInputSurface<T> {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl<T: 'static + GetValue> Element for TextInputSurface<T> {
    type RequestLayoutState = ();
    type PrepaintState = (ShapedLine, Pixels);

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
        _bounds: gpui::Bounds<gpui::Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Self::PrepaintState {
        let val = self.input_entity.read(cx).val();
        let font = window.text_style().font();
        let theme = get_theme();
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());

        let text_run = TextRun {
            len: val.len(),
            font,
            color: rgb(theme.text).into(),
            background_color: Some(rgb(theme.bg).into()),
            ..Default::default()
        };

        let shaped_line = window
            .text_system()
            .shape_line(val.into(), font_size, &[text_run], None);

        (shaped_line, window.line_height())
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
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Err(e) = prepaint.0.paint(
                bounds.origin,
                prepaint.1,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            ) {
                eprintln!("Failed to print text input line: {}", e);
            }
        });
    }
}

use gpui::{App, AppContext, Context, ParentElement, Render, Styled, WindowOptions, div, rgb};
use std::path::Path;

use crate::document::Document;

pub struct Editor {
    document: Document,
}

impl Editor {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let path = std::env::args()
            .nth(1)
            .expect("Failed to load path to file");
        let document = Document::open(Path::new(&path)).expect("Failed to load document");

        Self { document }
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

        cx.open_window(window_options, |_, cx| cx.new(|cx| Self::new(cx)))
            .expect("failed to open window");
    }
}

impl Render for Editor {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .bg(rgb(0x2d353b))
            .text_color(rgb(0xffffff))
            .flex_col()
            .gap_y_1()
            .children(
                self.document
                    .get_lines()
                    .iter()
                    .map(|line| div().child(line.clone())),
            )
    }
}

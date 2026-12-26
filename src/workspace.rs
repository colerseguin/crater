use std::path::Path;

use gpui::{
    AnyView, App, AppContext, Context, Entity, Focusable, ParentElement, Render, Styled, Window,
    WindowOptions, div, prelude::FluentBuilder, px, rgb,
};

use crate::{
    command_line::{CommandLine, CommandLineEvent, CommandLineEventOption},
    document::Document,
    editor::{Editor, Mode, OpenViewEvent, ViewOption},
    ui::get_theme,
};

pub struct Workspace {
    editor_entity: Entity<Editor>,
    cmd_line_entity: Entity<CommandLine>,
    active_view: Option<AnyView>,
}

impl Workspace {
    fn create(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = std::env::args()
            .nth(1)
            .expect("Failed to load path from arguments.");
        let document =
            Document::open(Path::new(&path)).expect("Failed to load document from path.");
        let editor_entity = cx.new(|cx| Editor::new(document, cx));
        let cmd_line_entity = cx.new(|cx| CommandLine::new(cx));

        cx.subscribe_in(
            &editor_entity,
            window,
            |this, _editor, event: &OpenViewEvent, window, cx| {
                match event.get() {
                    ViewOption::CmdLine(mode) => {
                        let cmd_line = this.cmd_line();
                        cmd_line.update(cx, |cmd, cx| {
                            cmd.open(mode, window, cx);
                        });
                        this.open_view(cmd_line, cx, window);
                    }
                    _ => {}
                }
                cx.notify();
            },
        )
        .detach();

        cx.subscribe_in(
            &cmd_line_entity,
            window,
            |this, _cmd_line, event: &CommandLineEvent, window, cx| {
                let option = event.get();
                match option {
                    CommandLineEventOption::Close => {
                        this.close_view(window, cx);
                    }
                    CommandLineEventOption::Search(val, direction) => {
                        this.editor_entity.update(cx, |editor, _cx| {
                            editor.state.load_search_results(val, direction);
                        });
                        this.close_view(window, cx);
                    }
                }
            },
        )
        .detach();

        Self {
            editor_entity,
            cmd_line_entity,
            active_view: None,
        }
    }

    pub fn editor(&self) -> Entity<Editor> {
        self.editor_entity.clone()
    }

    pub fn cmd_line(&self) -> Entity<CommandLine> {
        self.cmd_line_entity.clone()
    }

    pub fn open_view<T: 'static + Render + Focusable>(
        &mut self,
        entity: Entity<T>,
        cx: &mut Context<'_, Workspace>,
        window: &mut Window,
    ) {
        let focus_handle = entity.focus_handle(cx);
        window.focus(&focus_handle, cx);
        self.active_view = Some(entity.into())
    }

    pub fn close_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_view = None;

        let focus_handle = self.editor_entity.update(cx, |editor, cx| {
            editor.state.mode = Mode::Normal;
            cx.notify();
            editor.focus_handle()
        });
        window.focus(&focus_handle, cx);
        cx.notify();
    }

    pub fn launch(cx: &mut App) {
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
            let app_view = cx.new(|cx| Self::create(window, cx));
            let focus_handle = app_view.read(cx).editor().read(cx).focus_handle();
            window.focus(&focus_handle, cx);

            app_view
        })
        .expect("failed to open window");
    }
}

impl Render for Workspace {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::prelude::Context<Self>,
    ) -> impl gpui::prelude::IntoElement {
        div()
            .size_full()
            .p_2()
            .flex()
            .flex_col()
            .gap_y_2()
            .bg(rgb(get_theme().bg))
            .font_family("JetBrainsMono Nerd Font")
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .child(self.editor_entity.clone()),
            )
            .when_some(self.active_view.clone(), |root, view| {
                root.child(div().flex_none().w_full().child(view))
            })
    }
}

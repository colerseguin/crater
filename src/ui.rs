use gpui::{Context, Render};

pub mod text_input;

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: u32,
    pub surface: u32,
    pub border: u32,
    pub text: u32,
    pub comment: u32,
    pub accent: u32,
    pub overlay: u32,
    pub cursor: u32,
    pub cursor_text: u32,
    pub selection: u32,
    pub cursor_line: u32,
    pub line_number: u32,
    pub line_number_active: u32,
    pub status_line_bg: u32,
    pub status_line_text: u32,
    pub mode_normal: u32,
    pub mode_insert: u32,
    pub mode_select: u32,
    pub error: u32,
    pub warning: u32,
    pub info: u32,
    pub hint: u32,
    pub diff_added: u32,
    pub diff_removed: u32,
    pub diff_modified: u32,
    pub indent_guide: u32,
    pub bracket_match: u32,
}

pub fn get_theme() -> Theme {
    Theme {
        bg: 0x2d353b,
        surface: 0x343f44,
        border: 0x4f585e,
        text: 0xd3c6aa,
        comment: 0x859289,
        accent: 0xa7c080,
        overlay: 0x3d484d,
        cursor: 0xd3c6aa,
        cursor_text: 0x2d353b,
        selection: 0x475258,
        cursor_line: 0x343f44,
        line_number: 0x7a8478,
        line_number_active: 0x9da9a0,
        status_line_bg: 0x475258,
        status_line_text: 0x9da9a0,
        mode_normal: 0xa7c080,
        mode_insert: 0xd3c6aa,
        mode_select: 0x7fbbb3,
        error: 0xe67e80,
        warning: 0xdbbc7f,
        info: 0x7fbbb3,
        hint: 0xa7c080,
        diff_added: 0xa7c080,
        diff_removed: 0xe67e80,
        diff_modified: 0x7fbbb3,
        indent_guide: 0x4f585e,
        bracket_match: 0x4d4c43,
    }
}

#[derive(Clone, Copy)]
pub struct SyntaxTheme {
    pub keyword: u32,
    pub operator: u32,
    pub tag: u32,
    pub label: u32,
    pub type_def: u32,
    pub namespace: u32,
    pub function: u32,
    pub constructor: u32,
    pub string: u32,
    pub member: u32,
    pub number: u32,
    pub boolean: u32,
    pub attribute: u32,
    pub comment: u32,
    pub variable: u32,
    pub constant: u32,
    pub punctuation: u32,
}

pub fn get_syntax_theme() -> SyntaxTheme {
    SyntaxTheme {
        keyword: 0xe67e80,
        operator: 0xe69875,
        tag: 0xe69875,
        label: 0xe69875,
        type_def: 0xdbbc7f,
        namespace: 0xdbbc7f,
        function: 0xa7c080,
        constructor: 0xa7c080,
        string: 0x83c092,
        member: 0x7fbbb3,
        number: 0xd699b6,
        boolean: 0xd699b6,
        attribute: 0xd699b6,
        comment: 0x859289,
        variable: 0xd3c6aa,
        constant: 0xd3c6aa,
        punctuation: 0x9da9a0,
    }
}

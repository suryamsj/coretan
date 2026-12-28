//! Semua perintah aplikasi beserta nama, shortcut, dan susunan menunya.
//! Menu native, menu cadangan, dan keyboard sama-sama membaca daftar ini.
use egui::{Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    InsertImage,
    ExportPng,
    ExportPngTransparent,
    ExportSvg,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    Group,
    Ungroup,
    ToFront,
    Forward,
    Backward,
    ToBack,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FitPage,
    FitSelection,
    Snap,
    LeftSidebar,
    RightSidebar,
    DarkMode,
    Shortcuts,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Do(Command),
    /// Perintah nyala-mati, tampil dengan tanda centang.
    Toggle(Command),
    Line,
}

/// Keadaan sebuah perintah saat ini.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Status {
    pub enabled: bool,
    pub checked: bool,
}

use Command::*;
use Item::*;

/// `Quit` nggak ada di sini karena tempatnya beda di tiap sistem operasi.
pub const MENUS: &[(&str, &[Item])] = &[
    (
        "File",
        &[
            Do(New),
            Do(Open),
            Line,
            Do(Save),
            Do(SaveAs),
            Line,
            Do(InsertImage),
            Line,
            Do(ExportPng),
            Do(ExportPngTransparent),
            Do(ExportSvg),
        ],
    ),
    (
        "Edit",
        &[
            Do(Undo),
            Do(Redo),
            Line,
            Do(Cut),
            Do(Copy),
            Do(Paste),
            Do(Duplicate),
            Do(Delete),
            Line,
            Do(SelectAll),
        ],
    ),
    ("Arrange", &[Do(ToFront), Do(Forward), Do(Backward), Do(ToBack), Line, Do(Group), Do(Ungroup)]),
    (
        "View",
        &[
            Toggle(LeftSidebar),
            Toggle(RightSidebar),
            Toggle(DarkMode),
            Line,
            Do(ZoomIn),
            Do(ZoomOut),
            Do(ZoomReset),
            Do(FitPage),
            Do(FitSelection),
            Line,
            Toggle(Snap),
        ],
    ),
    ("Help", &[Do(Shortcuts)]),
];

impl Command {
    pub fn all() -> impl Iterator<Item = Command> {
        let listed = MENUS.iter().flat_map(|m| m.1).filter_map(|i| match i {
            Do(c) | Toggle(c) => Some(*c),
            Line => None,
        });
        listed.chain([Quit])
    }

    pub fn label(self) -> &'static str {
        match self {
            New => "New",
            Open => "Open...",
            Save => "Save",
            SaveAs => "Save as...",
            InsertImage => "Add image...",
            ExportPng => "Export as PNG...",
            ExportPngTransparent => "Export as transparent PNG...",
            ExportSvg => "Export as SVG...",
            Quit if cfg!(windows) => "Exit",
            Quit => "Quit Coretan",
            Undo => "Undo",
            Redo => "Redo",
            Cut => "Cut",
            Copy => "Copy",
            Paste => "Paste",
            Duplicate => "Duplicate",
            Delete => "Delete",
            SelectAll => "Select all",
            Group => "Group",
            Ungroup => "Ungroup",
            ToFront => "Bring to front",
            Forward => "Bring forward",
            Backward => "Send backward",
            ToBack => "Send to back",
            ZoomIn => "Zoom in",
            ZoomOut => "Zoom out",
            ZoomReset => "Actual size",
            FitPage => "Fit page",
            FitSelection => "Fit selection",
            Snap => "Snap to grid",
            LeftSidebar => "Shapes sidebar",
            RightSidebar => "Style sidebar",
            DarkMode => "Dark mode",
            Shortcuts => "Keyboard shortcuts",
        }
    }

    /// Selalu pakai Cmd/Ctrl: shortcut tanpa itu bakal nyangkut di menu native saat orang mengetik.
    pub fn shortcut(self) -> Option<KeyboardShortcut> {
        let (shift, key) = match self {
            New => (false, Key::N),
            Open => (false, Key::O),
            Save => (false, Key::S),
            SaveAs => (true, Key::S),
            Quit => (false, Key::Q),
            Undo => (false, Key::Z),
            Redo => (true, Key::Z),
            Cut => (false, Key::X),
            Copy => (false, Key::C),
            Paste => (false, Key::V),
            Duplicate => (false, Key::D),
            SelectAll => (false, Key::A),
            Group => (false, Key::G),
            Ungroup => (true, Key::G),
            ToFront => (true, Key::CloseBracket),
            Forward => (false, Key::CloseBracket),
            Backward => (false, Key::OpenBracket),
            ToBack => (true, Key::OpenBracket),
            ZoomIn => (false, Key::Equals),
            ZoomOut => (false, Key::Minus),
            ZoomReset => (false, Key::Num0),
            FitPage => (false, Key::Num1),
            FitSelection => (false, Key::Num2),
            LeftSidebar => (false, Key::B),
            RightSidebar => (true, Key::B),
            InsertImage | ExportPng | ExportPngTransparent | ExportSvg | Delete | Snap | DarkMode
            | Shortcuts => return None,
        };
        let shift = if shift { Modifiers::SHIFT } else { Modifiers::NONE };
        Some(KeyboardShortcut::new(Modifiers::COMMAND | shift, key))
    }

    /// Perintah untuk kombinasi tombol yang ditekan bareng Cmd/Ctrl.
    pub fn from_key(key: Key, shift: bool) -> Option<Self> {
        // Dengan Shift, sistem melaporkan simbolnya, bukan tombolnya.
        let key = match key {
            Key::OpenCurlyBracket => Key::OpenBracket,
            Key::CloseCurlyBracket => Key::CloseBracket,
            Key::Plus => return Some(ZoomIn),
            Key::Y => return Some(Redo),
            k => k,
        };
        Self::all().find(|c| c.shortcut().is_some_and(|s| s.logical_key == key && s.modifiers.shift == shift))
    }

    /// Punya arti sendiri di dalam kotak teks, jadi diteruskan ke sana saat mengetik.
    pub fn edits_text(self) -> bool {
        matches!(self, Undo | Redo | Cut | Copy | Paste | SelectAll)
    }

    /// Aman dijalankan di tengah mengetik label.
    pub fn while_typing(self) -> bool {
        self.edits_text()
            || matches!(
                self,
                New | Open
                    | Save
                    | SaveAs
                    | Quit
                    | ZoomIn
                    | ZoomOut
                    | ZoomReset
                    | LeftSidebar
                    | RightSidebar
                    | DarkMode
                    | Shortcuts
            )
    }
}

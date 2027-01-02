//! Semua perintah aplikasi beserta nama, shortcut, dan susunan menunya.
//! Menu native, menu cadangan, dan keyboard sama-sama membaca daftar ini.
use egui::{Key, KeyboardShortcut, Modifiers};

/// Paling banyak segini file terakhir yang diingat.
pub const RECENT: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    New,
    /// File terakhir nomor sekian; 0 = yang paling baru.
    Recent(u8),
    ClearRecent,
    Templates,
    SaveTemplate,
    Versions,
    Recover,
    Open,
    Save,
    SaveAs,
    InsertImage,
    FromText,
    ExportPng,
    ExportPngTransparent,
    ExportSvg,
    ExportPdf,
    ExportDrawio,
    ExportExcalidraw,
    Settings,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    CopyImage,
    CopyMermaid,
    Duplicate,
    Delete,
    SelectAll,
    Find,
    Group,
    Ungroup,
    Locked,
    UnlockAll,
    ToFront,
    Forward,
    Backward,
    ToBack,
    AutoLayout,
    RemoveAutoLayout,
    TidyDown,
    TidyAcross,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FitPage,
    FitSelection,
    Snap,
    LeftSidebar,
    RightSidebar,
    Notes,
    DarkMode,
    English,
    Indonesian,
    Present,
    PresentSteps,
    Simulate,
    LogosByName,
    Shortcuts,
    Tour,
    Updates,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Do(Command),
    /// Perintah nyala-mati, tampil dengan tanda centang.
    Toggle(Command),
    /// Submenu file terakhir; isinya berubah-ubah.
    Recent,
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

/// `Settings` dan `Quit` nggak ada di sini karena tempatnya beda di tiap sistem operasi.
pub const MENUS: &[(&str, &[Item])] = &[
    (
        "File",
        &[
            Do(New),
            Do(Templates),
            Do(Open),
            Item::Recent,
            Line,
            Do(Save),
            Do(SaveAs),
            Do(SaveTemplate),
            Do(Versions),
            Do(Recover),
            Line,
            Do(InsertImage),
            Do(FromText),
            Line,
            Do(ExportPdf),
            Do(ExportPng),
            Do(ExportPngTransparent),
            Do(ExportSvg),
            Line,
            Do(ExportDrawio),
            Do(ExportExcalidraw),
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
            Do(CopyImage),
            Do(CopyMermaid),
            Do(Paste),
            Do(Duplicate),
            Do(Delete),
            Line,
            Do(SelectAll),
            Line,
            Do(Find),
        ],
    ),
    (
        "Arrange",
        &[
            Do(ToFront),
            Do(Forward),
            Do(Backward),
            Do(ToBack),
            Line,
            Do(Group),
            Do(Ungroup),
            Line,
            Toggle(Locked),
            Do(UnlockAll),
            Line,
            Do(AutoLayout),
            Do(RemoveAutoLayout),
            Line,
            Do(TidyDown),
            Do(TidyAcross),
            Line,
            Do(LogosByName),
        ],
    ),
    (
        "View",
        &[
            Toggle(LeftSidebar),
            Toggle(RightSidebar),
            Toggle(Notes),
            Toggle(DarkMode),
            Line,
            Do(ZoomIn),
            Do(ZoomOut),
            Do(ZoomReset),
            Do(FitPage),
            Do(FitSelection),
            Line,
            Toggle(Snap),
            Line,
            Toggle(English),
            Toggle(Indonesian),
            Line,
            Do(Present),
            Do(PresentSteps),
            Line,
            Toggle(Simulate),
        ],
    ),
    ("Help", &[Do(Tour), Do(Shortcuts), Line, Do(Updates)]),
];

impl Command {
    pub fn all() -> impl Iterator<Item = Command> {
        let listed = MENUS.iter().flat_map(|m| m.1).filter_map(|i| match i {
            Do(c) | Toggle(c) => Some(*c),
            Item::Recent | Line => None,
        });
        listed.chain([Settings, Quit, ClearRecent])
    }

    pub fn label(self) -> &'static str {
        match self {
            New => "New",
            Templates => "Templates...",
            SaveTemplate => "Save page as a template...",
            Versions => "Version history...",
            Recover => "Recover unsaved...",
            Open => "Open...",
            Command::Recent(_) => "Open recent",
            ClearRecent => "Clear this list",
            Save => "Save",
            SaveAs => "Save as...",
            InsertImage => "Add image...",
            FromText => "Diagram from text...",
            ExportPdf => "Export as PDF...",
            ExportDrawio => "Export to draw.io...",
            ExportExcalidraw => "Export to Excalidraw...",
            ExportPng => "Export as PNG...",
            ExportPngTransparent => "Export as transparent PNG...",
            ExportSvg => "Export as SVG...",
            Settings => "Settings...",
            Quit if cfg!(windows) => "Exit",
            Quit => "Quit Coretan",
            Undo => "Undo",
            Redo => "Redo",
            Cut => "Cut",
            Copy => "Copy",
            CopyImage => "Copy as image",
            CopyMermaid => "Copy as Mermaid",
            Paste => "Paste",
            Duplicate => "Duplicate",
            Delete => "Delete",
            SelectAll => "Select all",
            Find => "Find text...",
            Group => "Group",
            Ungroup => "Ungroup",
            ToFront => "Bring to front",
            Forward => "Bring forward",
            Backward => "Send backward",
            ToBack => "Send to back",
            AutoLayout => "Auto layout",
            RemoveAutoLayout => "Remove auto layout",
            TidyDown => "Tidy up, top to bottom",
            TidyAcross => "Tidy up, left to right",
            ZoomIn => "Zoom in",
            ZoomOut => "Zoom out",
            ZoomReset => "Actual size",
            FitPage => "Fit page",
            FitSelection => "Fit selection",
            Locked => "Lock in place",
            UnlockAll => "Unlock everything on this page",
            Snap => "Snap to grid",
            LeftSidebar => "Shapes sidebar",
            RightSidebar => "Style sidebar",
            Notes => "Page notes",
            DarkMode => "Dark mode",
            // Nama bahasa selalu ditulis dalam bahasanya sendiri.
            English => "English",
            Indonesian => "Bahasa Indonesia",
            Present => "Present",
            PresentSteps => "Present step by step",
            Simulate => "Simulate load",
            LogosByName => "Add logos by name",
            Shortcuts => "Keyboard shortcuts",
            Tour => "Take the tour",
            Updates => "Check for updates...",
        }
    }

    /// Selalu pakai Cmd/Ctrl: shortcut tanpa itu bakal nyangkut di menu native saat orang mengetik.
    pub fn shortcut(self) -> Option<KeyboardShortcut> {
        let (shift, key) = match self {
            New => (false, Key::N),
            Templates => (true, Key::N),
            Open => (false, Key::O),
            Save => (false, Key::S),
            SaveAs => (true, Key::S),
            Settings => (false, Key::Comma),
            Quit => (false, Key::Q),
            Undo => (false, Key::Z),
            Redo => (true, Key::Z),
            Cut => (false, Key::X),
            Copy => (false, Key::C),
            CopyImage => (true, Key::C),
            CopyMermaid => (true, Key::M),
            Paste => (false, Key::V),
            Duplicate => (false, Key::D),
            SelectAll => (false, Key::A),
            Find => (false, Key::F),
            Group => (false, Key::G),
            Ungroup => (true, Key::G),
            Locked => (true, Key::K),
            ToFront => (true, Key::CloseBracket),
            Forward => (false, Key::CloseBracket),
            Backward => (false, Key::OpenBracket),
            ToBack => (true, Key::OpenBracket),
            AutoLayout => (true, Key::A),
            TidyDown => (false, Key::L),
            TidyAcross => (true, Key::L),
            FromText => (true, Key::T),
            ExportPdf => (false, Key::P),
            Present => (true, Key::P),
            Simulate => (false, Key::R),
            ZoomIn => (false, Key::Equals),
            ZoomOut => (false, Key::Minus),
            ZoomReset => (false, Key::Num0),
            FitPage => (false, Key::Num1),
            FitSelection => (false, Key::Num2),
            LeftSidebar => (false, Key::B),
            RightSidebar => (true, Key::B),
            Notes => (false, Key::J),
            RemoveAutoLayout
            | InsertImage
            | SaveTemplate
            | Versions
            | Recover
            | ExportPng
            | ExportPngTransparent
            | ExportSvg
            | ExportDrawio
            | ExportExcalidraw
            | Delete
            | UnlockAll
            | Snap
            | DarkMode
            | PresentSteps
            | LogosByName
            | English
            | Indonesian
            | Shortcuts
            | Tour
            | Updates
            | Command::Recent(_)
            | ClearRecent => {
                return None;
            }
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
                    | Command::Recent(_)
                    | ClearRecent
                    | Tour
                    | Save
                    | SaveAs
                    | Quit
                    | Find
                    | ZoomIn
                    | ZoomOut
                    | ZoomReset
                    | LeftSidebar
                    | RightSidebar
                    | Notes
                    | DarkMode
                    | English
                    | Indonesian
                    | Shortcuts
                    | Updates
                    | Settings
            )
    }
}

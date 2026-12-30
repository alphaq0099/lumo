//! Lucide 0.468.0 glyph subset. See assets/lucide-LICENSE.
use egui::{Color32, FontFamily, FontId, Painter, Rect};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Prev = 0xe072,
    Next = 0xe073,
    RotateL = 0xe14b,
    RotateR = 0xe14c,
    FlipH = 0xe360,
    FlipV = 0xe362,
    Crop = 0xe0af,
    Redo = 0xe29f,
    Link = 0xe108,
    Unlink = 0xe19c,
    Undo = 0xe2a0,
    Open = 0xe246,
    Save = 0xe0b6,
    Plus = 0xe140,
    Minus = 0xe11f,
    Left = 0xe12d,
    Bottom = 0xe430,
    Right = 0xe435,
    Close = 0xe1b1,
    Star = 0xe179,
    Image = 0xe0f9,
    Images = 0xe5c8,
    File = 0xe0d0,
    Monitor = 0xe120,
    AddFolder = 0xe0de,
    Book = 0xe063,
    Sun = 0xe17b,
    Snow = 0xe168,
    Mono = 0xe0a1,
    Leaf = 0xe2dd,
    Sliders = 0xe299,
    Down = 0xe071,
    Disk = 0xe150,
    Copy = 0xe0a2,
    Exit = 0xe111,
    Max = 0xe115,
    Fit = 0xe219,
    Play = 0xe13f,
    Refresh = 0xe148,
    Detail = 0xe191,
    Check = 0xe070,
    Back = 0xe04c,
    Settings = 0xe244,
    Focus = 0xe29d,
    Width = 0xe1c5,
}
pub fn family() -> FontFamily {
    FontFamily::Name("Lucide".into())
}
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let glyph = char::from_u32(icon as u32).unwrap();
    let galley = p.layout_no_wrap(
        glyph.to_string(),
        FontId::new(rect.width().min(rect.height()), family()),
        color,
    );
    p.galley(
        rect.center() - galley.mesh_bounds.center().to_vec2(),
        galley,
        color,
    );
}

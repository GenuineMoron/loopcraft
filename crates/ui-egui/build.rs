//! Optional build input: with `CRAFT_FONTS_DIR=<absolute path to a storytold/craft-fonts checkout>`,
//! embed its sans faces as fallbacks behind Roboto Condensed, so names typed in other scripts
//! (Japanese, Chinese, Korean, Arabic, Hebrew, Thai, Devanagari, Georgian, symbols) are drawn
//! instead of boxes. Unset, the table is empty and LoopCraft uses its own font alone. craft-fonts is
//! never a Cargo dependency (craftrules standards/fonts.md); release builds set
//! `CRAFT_FONTS_REQUIRED=1`. The web build embeds none: it has a size budget.

/// The faces for names in other scripts, in fallback order: Japanese before Chinese, so shared Han
/// characters take Japanese forms.
const FAMILIES: &[&str] = &[
    "BIZ UDPGothic",
    "Noto Sans CJK SC",
    "NanumGothic",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Thai",
    "Noto Sans Devanagari",
    "Noto Sans Georgian",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let wasm = craft_fonts_build::target_is_wasm();
    let embedded = craft_fonts_build::Embed::documents(FAMILIES).filter(move |face| !wasm && face.style == "Regular").write("craft_fonts.rs");
    if let Err(e) = embedded {
        println!("cargo::error={e}");
    }
}

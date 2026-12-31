//! The colors and the letters, as in the table "แบบอ้างอิงหน้าตา" of docs/PLAN.md.

use alovira::{Color, Finish, OwnColor, Theme};
use plumora_settings::Accent;

/// An accent in light and in dark surroundings. White can be read on all of them.
pub fn accent_colors(accent: Accent) -> [Color; 2] {
    match accent {
        Accent::Purple => [0x6A57D5, 0x8576EA],
        Accent::Blue => [0x2F6FE4, 0x5A8FEE],
        Accent::Teal => [0x0E8080, 0x2F9C98],
        Accent::Green => [0x2A8745, 0x48A062],
        Accent::Orange => [0xC2560C, 0xD9742E],
        Accent::Pink => [0xC4377A, 0xD95F98],
        Accent::Gray => [0x5C6470, 0x848C99],
    }
    .map(Color::hex)
}

/// For what somebody should look at.
pub const CALLS: Color = Color::hex(0xFF8A2B);

/// What the bar and all panels are made of. What is behind them shines through, blurred.
pub const GROUND: OwnColor = OwnColor::new("ground", LIGHT, DARK);
const LIGHT: Color = Color::hex(0xFBFBFC);
const DARK: Color = Color::hex(0x42434E);
const SOLID: f32 = 0.72;
/// The same where nothing can be blurred: what is behind must not disturb the letters.
const SOLID_WITHOUT_BLUR: f32 = 0.95;

/// What windows are made of. People read in them for long, so hardly anything shines through.
pub const WINDOW: OwnColor = OwnColor::new("window", LIGHT_WINDOW, DARK_WINDOW);
const LIGHT_WINDOW: Color = Color::hex(0xF3F2F8);
const DARK_WINDOW: Color = Color::hex(0x2A2B33);
const SOLID_WINDOW: f32 = 0.97;

const FONT: &str = "Noto Sans";
/// Else an old font draws many of them in black and white.
const EMOJI: &str = "Noto Color Emoji";

/// `blurs` says whether the window manager can blur what is behind a panel.
pub fn theme(dark: bool, accent: Accent, blurs: bool) -> Theme {
    let solid = if blurs { SOLID } else { SOLID_WITHOUT_BLUR };
    let (light, dark_one) = (LIGHT.fade(solid), DARK.fade(solid));
    let mut theme = if dark { Theme::dark() } else { Theme::default() };
    theme = theme.made_of(Finish::flat(light, dark_one));
    theme.set_color(GROUND.name(), light, dark_one);
    let window = if blurs { SOLID_WINDOW } else { 1.0 };
    theme.set_color(WINDOW.name(), LIGHT_WINDOW.fade(window), DARK_WINDOW.fade(window));
    theme.accent = accent_colors(accent)[usize::from(dark)];
    theme.font = Some(FONT.to_string());
    theme.fallback_fonts = vec![EMOJI.to_string()];
    theme
}

/// Of the title of a window.
#[derive(Clone, Copy, Debug)]
pub struct TitleColors {
    pub ground: Color,
    /// Around the window.
    pub line: Color,
    pub text: Color,
    /// The text of a window that is not used now.
    pub quiet: Color,
    /// For what somebody should look at.
    pub accent: Color,
}

pub fn title_colors(dark: bool, accent: Accent) -> TitleColors {
    let [ground, line, text, quiet] =
        if dark { [0x42434E, 0x565866, 0xF7F7FA, 0xC3C5D0] } else { [0xF0F0F3, 0xDCDCE3, 0x26272C, 0x6B6E78] };
    TitleColors {
        ground: Color::hex(ground),
        line: Color::hex(line),
        text: Color::hex(text),
        quiet: Color::hex(quiet),
        accent: accent_colors(accent)[usize::from(dark)],
    }
}

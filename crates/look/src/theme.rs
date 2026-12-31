//! The colors and the letters, as in the table "แบบอ้างอิงหน้าตา" of docs/PLAN.md.

use alovira::{Color, Finish, OwnColor, Theme};

/// The accent in light and in dark surroundings.
const ACCENT: [Color; 2] = [Color::hex(0x6A57D5), Color::hex(0x8576EA)];

/// What the bar and all panels are made of. What is behind them shines through, blurred.
pub(crate) const GROUND: OwnColor = OwnColor::new("ground", LIGHT, DARK);
const LIGHT: Color = Color::hex(0xFBFBFC);
const DARK: Color = Color::hex(0x42434E);
const SOLID: f32 = 0.72;
/// The same where nothing can be blurred: what is behind must not disturb the letters.
const SOLID_WITHOUT_BLUR: f32 = 0.95;

const FONT: &str = "Noto Sans";
/// Else an old font draws many of them in black and white.
const EMOJI: &str = "Noto Color Emoji";

/// `blurs` says whether the window manager can blur what is behind a panel.
pub fn theme(dark: bool, blurs: bool) -> Theme {
    let solid = if blurs { SOLID } else { SOLID_WITHOUT_BLUR };
    let (light, dark_one) = (LIGHT.fade(solid), DARK.fade(solid));
    let mut theme = if dark { Theme::dark() } else { Theme::default() };
    theme = theme.made_of(Finish::flat(light, dark_one));
    theme.set_color(GROUND.name(), light, dark_one);
    theme.accent = ACCENT[usize::from(dark)];
    theme.font = Some(FONT.to_string());
    theme.fallback_fonts = vec![EMOJI.to_string()];
    theme
}

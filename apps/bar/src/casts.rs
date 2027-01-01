//! Who sees the screens now, and the videos that are made. Nobody should have to look for it, or for a way to end it.

use alovira::{Color, Icon, TextStyle, Ui, Weight, icons, vec2};
use plumora_base::complain;
use plumora_look::link::{Act, Cast, CastAct, CastKind, CastWish};
use plumora_look::words::{now, to_say};
use plumora_look::{Before, Choice, Desktop, Item, button, layout_line, open_drawing};

use crate::rail::Rail;
use crate::teller::Teller;

const ONE: f32 = 40.0;
/// Around a sign, so that two of them do not touch.
const ROOM: f32 = 3.0;
const HIGH: f32 = 28.0;
const RED: Color = Color::rgb(0.86, 0.15, 0.18);
const TIME: TextStyle = TextStyle::new(13.0).weight(Weight::Semibold).max_lines(1);

/// What can be chosen in the menu.
#[derive(Clone, Debug)]
pub enum Does {
    Act(CastAct),
    Draw,
}

pub fn act(does: Does, desktop: &mut Desktop) {
    match does {
        Does::Act(act) => drop(desktop.act(Act::Cast(act))),
        Does::Draw => {
            if let Err(error) = open_drawing() {
                complain!("nobody can draw on the screen: {error}");
            }
        }
    }
}

#[derive(Default)]
pub struct Casts(Vec<Cast>);

/// So long it goes on already.
fn time(seconds: i64) -> String {
    if seconds < 0 {
        // It begins then.
        return seconds.to_string();
    }
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

impl Casts {
    pub fn hear(&mut self, casts: Vec<Cast>) {
        self.0 = casts;
    }

    /// The videos are beside each other, and all that others see is behind one sign.
    fn signs(&self) -> Vec<Option<&Cast>> {
        let videos = self.0.iter().filter(|cast| cast.kind == CastKind::Video);
        let others = self.0.iter().any(|cast| cast.kind != CastKind::Video);
        videos.map(Some).chain(others.then_some(None)).collect()
    }

    fn long_of(sign: Option<&Cast>, rail: &Rail) -> f32 {
        // The longest time of less than an hour has room without the bar changing all the time.
        match sign {
            Some(cast) if !rail.is_upright => {
                if age(cast) < 3600 {
                    78.0
                } else {
                    94.0
                }
            }
            _ => ONE,
        }
    }

    pub fn long(&self, rail: &Rail) -> f32 {
        self.signs().into_iter().map(|sign| Self::long_of(sign, rail) + 2.0 * ROOM).sum()
    }

    /// Returns where a menu opens, and for which video. Without one it is for those who see something.
    pub fn show(
        &self,
        ui: &mut Ui,
        teller: &mut Teller,
        mut start: f32,
        desktop: &mut Desktop,
    ) -> Option<(alovira::Rect, Option<u32>)> {
        let rail = teller.rail;
        let mut opens = None;
        for (number, sign) in self.signs().into_iter().enumerate() {
            let long = Self::long_of(sign, &rail);
            let place = rail.place(start + ROOM, long);
            start += long + 2.0 * ROOM;
            let response = button(ui, ("cast", number), place, false);
            let high = HIGH.min(place.height());
            let pill = alovira::Rect::from_center_size(place.center(), vec2(place.width(), high));
            let uses = self.0.iter().any(|cast| cast.kind == CastKind::Uses);
            let (ground, icon) = match sign {
                Some(_) => (RED, icons::STOP),
                None if uses => (ui.ctx.theme.accent, icons::MOUSE),
                None => (ui.ctx.theme.accent, icons::DISPLAY_SHARE),
            };
            ui.painter().fill(pill, 0.5 * high, if response.hovered { ground.fade(0.85) } else { ground });
            let ink = ground.contrasting();
            match sign {
                Some(cast) => {
                    self.video(ui, pill, (cast, icon, ink), &rail);
                    teller.tell(ui, &response, place, desktop.words.say("Stop the video"));
                    if response.clicked {
                        desktop.act(Act::Cast(CastAct { number: Some(cast.number), does: CastWish::End }));
                    }
                    if response.secondary_clicked {
                        opens = Some((place, Some(cast.number)));
                    }
                }
                None => {
                    ui.painter().icon(pill.center(), 18.0, icon, ink);
                    teller.tell(ui, &response, place, &self.said(desktop));
                    if response.clicked || response.secondary_clicked {
                        opens = Some((place, None));
                    }
                }
            }
        }
        opens
    }

    fn video(&self, ui: &mut Ui, pill: alovira::Rect, (cast, icon, ink): (&Cast, Icon, Color), rail: &Rail) {
        if rail.is_upright {
            return ui.painter().icon(pill.center(), 14.0, icon, ink);
        }
        let text = layout_line(ui, &time(age(cast)), &TIME, pill.width());
        let (sign, left) = if rail.is_mirrored {
            (pill.max.x - 17.0, pill.max.x - 30.0 - text.size.x)
        } else {
            (pill.min.x + 17.0, pill.min.x + 30.0)
        };
        ui.painter().icon(vec2(sign, pill.center().y), 13.0, icon, ink);
        ui.painter().text(vec2(left.round(), (pill.center().y - 0.5 * text.size.y).round()), &text, ink);
        ui.ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    fn others(&self) -> impl Iterator<Item = &Cast> {
        self.0.iter().filter(|cast| cast.kind != CastKind::Video)
    }

    fn said(&self, desktop: &Desktop) -> String {
        self.others().map(|cast| about(cast, desktop)).collect::<Vec<_>>().join(" · ")
    }

    /// What can be done while the video with this number is made.
    fn menu_of_video(number: u32, desktop: &Desktop) -> Vec<Item<Does>> {
        let item = |text: &str, icon: Option<Icon>, does| {
            Item::Choice(Choice {
                text: desktop.words.say(text).to_string(),
                before: icon.map(Before::Sign),
                is_off: icon.is_none(),
                opens: false,
                does,
            })
        };
        vec![
            item(to_say("Draw on the screen"), Some(icons::PENCIL), Does::Draw),
            // Only the keys can tell the window manager.
            item(to_say("See it larger: Super and + or −"), None, Does::Draw),
            Item::Line,
            item(
                to_say("Stop the video"),
                Some(icons::STOP),
                Does::Act(CastAct { number: Some(number), does: CastWish::End }),
            ),
        ]
    }

    /// For the video, or for each of those who see something: who it is, and a way to change it and to end it.
    pub fn menu(&self, video: Option<u32>, desktop: &Desktop) -> Vec<Item<Does>> {
        if let Some(number) = video {
            return Self::menu_of_video(number, desktop);
        }
        let mut items = Vec::new();
        for cast in self.others() {
            if !items.is_empty() {
                items.push(Item::Line);
            }
            let does = |does| Does::Act(CastAct { number: Some(cast.number), does });
            let item = |text: String, icon: Option<Icon>, wish| {
                Item::Choice(Choice {
                    text,
                    before: icon.map(Before::Sign),
                    is_off: icon.is_none(),
                    opens: false,
                    does: does(wish),
                })
            };
            items.push(item(about(cast, desktop), None, CastWish::Change));
            if !cast.what.is_empty() {
                let text = desktop.words.say("Show something else").to_string();
                items.push(item(text, Some(icons::DISPLAY), CastWish::Change));
            }
            items.push(item(desktop.words.say("End it").to_string(), Some(icons::STOP), CastWish::End));
        }
        items
    }
}

fn age(cast: &Cast) -> i64 {
    now().timestamp().as_second() - cast.since
}

fn about(cast: &Cast, desktop: &Desktop) -> String {
    let words = &desktop.words;
    let program = if cast.who.is_empty() { words.say("A program") } else { &cast.who };
    let what = cast.what.join(", ");
    match cast.kind {
        CastKind::Uses => words.fill(to_say("{program} can use this computer"), &[("program", program)]),
        _ => words.fill(to_say("{program} shows {what}"), &[("program", program), ("what", &what)]),
    }
}

#[cfg(test)]
mod tests {
    use super::time;

    #[test]
    fn the_time_is_short() {
        assert_eq!(time(-3), "-3");
        assert_eq!([0, 59, 61, 3600, 36_061].map(time), ["0:00", "0:59", "1:01", "1:00:00", "10:01:01"]);
    }
}

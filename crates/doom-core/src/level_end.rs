//! The end of a level (`G_DoCompleted` in `g_game.c`), and what happens in the
//! tics until the next one starts: the statistics (`wi_stuff.c`) and the story
//! (`f_finale.c`). Only what the game goes on from is here. The pictures, the
//! music and the cast of monsters after the last level are not ported yet.

use crate::{
    game::{Game, GameAction, GameMode, GameState, BT_ATTACK, BT_USE, TICRATE},
    info::MF_SHADOW,
    sounds::{SFX_BAREXP, SFX_PISTOL, SFX_SGCOCK},
    strings::{E1TEXT, E2TEXT, E3TEXT, E4TEXT},
    unported::SoundOrigin,
};

/// The time in seconds that a level should take, by episode (`pars`).
const PARS: [[i32; 10]; 4] = [
    [0; 10],
    [0, 30, 75, 120, 90, 165, 180, 180, 30, 165],
    [0, 90, 90, 90, 120, 90, 360, 240, 30, 170],
    [0, 90, 45, 90, 150, 90, 90, 165, 30, 135],
];

/// The same for DOOM II (`cpars`). The fourth episode has none of its own, and
/// the original reads these.
#[rustfmt::skip]
const CPARS: [i32; 32] = [
    30, 90, 120, 120, 90, 150, 120, 120, 270, 90,
    210, 150, 150, 150, 210, 150, 420, 150, 210, 150,
    240, 150, 180, 150, 150, 300, 330, 420, 300, 180,
    120, 30,
];

/// `SHOWNEXTLOCDELAY`: for so many seconds the map shows the next level.
const SHOWNEXTLOCDELAY: i32 = 4;

/// `TEXTSPEED` and `TEXTWAIT`: tics for each letter of a story, and after it.
const TEXTSPEED: i32 = 3;
const TEXTWAIT: i32 = 250;

/// `stateenum_t`: what is shown after a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    StatCount,
    ShowNextLoc,
    NoState,
}

/// The numbers that are counted: to where, or how far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// In percent.
    pub kills: i32,
    pub items: i32,
    pub secret: i32,
    /// In seconds.
    pub time: i32,
    pub par: i32,
}

/// `wbstartstruct_t` and the variables of `wi_stuff.c`.
#[derive(Debug, Clone, Default)]
pub struct Intermission {
    /// The level that was left and the next one, counted from 0. A secret exit
    /// where there is none leaves the last `next` as it was.
    pub last: i32,
    pub next: i32,
    pub goal: Counts,
    pub shown: Counts,
    pub page: Page,
    /// `sp_state`: what is counted. Odd numbers are pauses, 10 is the end.
    pub step: i32,
    /// `cnt_pause`
    pause: i32,
    /// `cnt`: the tics that are left of the page.
    left: i32,
    /// `bcnt`
    pub tics: i32,
    /// `acceleratestage`: the player pressed a button.
    accelerate: bool,
}

/// `finalestage_t`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinaleStage {
    #[default]
    Text,
    ArtScreen,
    Cast,
}

/// The variables of `f_finale.c`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Finale {
    pub stage: FinaleStage,
    /// `finalecount`
    pub tics: i32,
}

impl Game {
    /// `G_DoCompleted`, with `G_PlayerFinishLevel` and `WI_Start`.
    pub(crate) fn completed(&mut self) {
        self.action = GameAction::Nothing;

        let mo = self.player_mo();
        self.thinkers[mo].flags &= !MF_SHADOW;
        let p = &mut self.player;
        p.powers = Default::default();
        p.cards = Default::default();
        p.extralight = 0;
        p.fixedcolormap = 0;
        p.damagecount = 0;
        p.bonuscount = 0;

        let commercial = self.mode == GameMode::Commercial;
        let map = self.map;
        if !commercial {
            match map {
                8 => {
                    self.action = GameAction::Victory;
                    return;
                }
                9 => p.didsecret = true,
                _ => {}
            }
        }

        let wi = &mut self.intermission;
        wi.last = map - 1;
        wi.next = match (commercial, self.secret_exit) {
            (true, true) => match map {
                15 => 30,
                31 => 31,
                _ => wi.next,
            },
            (true, false) if matches!(map, 31 | 32) => 15,
            (false, true) => 8,
            // Back from the secret level.
            (false, false) if map == 9 => match self.episode {
                1 => 3,
                2 => 5,
                3 => 6,
                4 => 2,
                _ => wi.next,
            },
            _ => map,
        };

        let par = match usize::try_from(self.episode) {
            _ if commercial => CPARS.get(map as usize - 1),
            Ok(episode @ ..4) => PARS[episode].get(map as usize),
            _ => CPARS.get(map as usize),
        };
        let percent = |count: i32, total: i32| count.wrapping_mul(100) / total.max(1);
        wi.goal = Counts {
            kills: percent(p.killcount, self.total_kills),
            items: percent(p.itemcount, self.total_items),
            secret: percent(p.secretcount, self.total_secret),
            time: self.leveltime / TICRATE,
            par: par.copied().unwrap_or(0),
        };
        wi.shown = Counts {
            kills: -1,
            items: -1,
            secret: -1,
            time: -1,
            par: -1,
        };
        wi.page = Page::StatCount;
        wi.step = 1;
        wi.pause = TICRATE;
        wi.tics = 0;
        wi.accelerate = false;
        self.gamestate = GameState::Intermission;
    }

    /// `WI_Ticker`
    pub(crate) fn intermission_ticker(&mut self) {
        self.check_for_accelerate();
        let wi = &mut self.intermission;
        wi.tics = wi.tics.wrapping_add(1);
        match wi.page {
            Page::StatCount => self.count_stats(),
            Page::ShowNextLoc => {
                wi.left -= 1;
                if wi.left == 0 || wi.accelerate {
                    wi.show(Page::NoState);
                }
            }
            Page::NoState => {
                wi.left -= 1;
                if wi.left == 0 {
                    self.world_done();
                }
            }
        }
    }

    /// `WI_checkForAccelerate`: a button counts when it goes down.
    fn check_for_accelerate(&mut self) {
        let p = &mut self.player;
        let attack = p.cmd.buttons & BT_ATTACK != 0;
        let using = p.cmd.buttons & BT_USE != 0;
        if (attack && !p.attackdown) || (using && !p.usedown) {
            self.intermission.accelerate = true;
        }
        p.attackdown = attack;
        p.usedown = using;
    }

    /// `WI_updateStats`
    fn count_stats(&mut self) {
        let commercial = self.mode == GameMode::Commercial;
        let wi = &mut self.intermission;
        let goal = wi.goal;
        let mut sounds = [None; 2];
        if wi.accelerate && wi.step != 10 {
            wi.accelerate = false;
            wi.shown = goal;
            wi.step = 10;
            sounds[0] = Some(SFX_BAREXP);
        }

        match wi.step {
            2 | 4 | 6 | 8 => {
                if wi.tics & 3 == 0 {
                    sounds[0] = Some(SFX_PISTOL);
                }
                let done = match wi.step {
                    2 => count_up(&mut wi.shown.kills, goal.kills, 2),
                    4 => count_up(&mut wi.shown.items, goal.items, 2),
                    6 => count_up(&mut wi.shown.secret, goal.secret, 2),
                    // Both have to be there.
                    _ => {
                        let time = count_up(&mut wi.shown.time, goal.time, 3);
                        count_up(&mut wi.shown.par, goal.par, 3) && time
                    }
                };
                if done {
                    sounds[1] = Some(SFX_BAREXP);
                    wi.step += 1;
                }
            }
            10 => {
                if wi.accelerate {
                    sounds[1] = Some(SFX_SGCOCK);
                    wi.show(if commercial {
                        Page::NoState
                    } else {
                        Page::ShowNextLoc
                    });
                }
            }
            _ => {
                wi.pause -= 1;
                if wi.pause == 0 {
                    wi.step += 1;
                    wi.pause = TICRATE;
                }
            }
        }
        for sound in sounds.into_iter().flatten() {
            self.start_sound(SoundOrigin::Nowhere, sound);
        }
    }

    /// `G_WorldDone`: the next level, or a story first.
    fn world_done(&mut self) {
        self.action = GameAction::WorldDone;
        if self.secret_exit {
            self.player.didsecret = true;
        }
        if self.mode == GameMode::Commercial {
            match self.map {
                15 | 31 if !self.secret_exit => {}
                6 | 11 | 15 | 20 | 30 | 31 => self.start_finale(),
                _ => {}
            }
        }
    }

    /// `F_StartFinale`
    pub(crate) fn start_finale(&mut self) {
        self.action = GameAction::Nothing;
        self.gamestate = GameState::Finale;
        self.finale = Finale::default();
    }

    /// `F_Ticker`
    pub(crate) fn finale_ticker(&mut self) {
        let commercial = self.mode == GameMode::Commercial;
        if commercial && self.finale.tics > 50 && self.player.cmd.buttons != 0 {
            if self.map == 30 {
                self.finale.stage = FinaleStage::Cast;
            } else {
                self.action = GameAction::WorldDone;
            }
        }
        self.finale.tics = self.finale.tics.wrapping_add(1);
        if commercial || self.finale.stage != FinaleStage::Text {
            return;
        }
        let text = match self.episode {
            1 => E1TEXT,
            2 => E2TEXT,
            3 => E3TEXT,
            _ => E4TEXT,
        };
        let letters = self.defs.strings.get(text).len() as i32;
        if self.finale.tics > letters * TEXTSPEED + TEXTWAIT {
            self.finale = Finale {
                stage: FinaleStage::ArtScreen,
                tics: 0,
            };
        }
    }
}

impl Intermission {
    /// `WI_initShowNextLoc` and `WI_initNoState`
    fn show(&mut self, page: Page) {
        self.page = page;
        self.accelerate = false;
        self.left = match page {
            Page::NoState => 10,
            _ => SHOWNEXTLOCDELAY * TICRATE,
        };
    }
}

/// Counts on, but not past the goal. Whether it is there.
fn count_up(shown: &mut i32, goal: i32, by: i32) -> bool {
    *shown = (*shown + by).min(goal);
    *shown == goal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{room, PLAYER};

    fn after(map: i32, secret: bool) -> Game {
        let mut g = room(0, &[PLAYER]);
        g.init_new(2, 1, 1).unwrap();
        g.map = map;
        g.player.cards[0] = true;
        g.secret_exit = secret;
        g.completed();
        g
    }

    #[test]
    fn the_next_level() {
        let next = |map, secret| after(map, secret).intermission.next + 1;
        assert_eq!([next(1, false), next(3, true), next(9, false)], [2, 9, 4]);
        assert_eq!(after(8, false).action, GameAction::Victory);
    }

    #[test]
    fn the_statistics_wait_for_a_button() {
        let mut g = after(1, false);
        assert!(!g.player.cards[0]);
        // Five pauses, and between them the numbers. The time to beat is 30.
        for _ in 0..1000 {
            g.intermission_ticker();
        }
        let wi = &g.intermission;
        assert_eq!((wi.page, wi.step, wi.shown.par), (Page::StatCount, 10, 30));

        // One press for the map, one for the next level, however long.
        let mut pages = Vec::new();
        for buttons in [BT_USE, BT_USE, 0, BT_ATTACK, 0] {
            g.player.cmd.buttons = buttons;
            g.intermission_ticker();
            pages.push(g.intermission.page);
        }
        use Page::{NoState, ShowNextLoc};
        assert_eq!(pages, [ShowNextLoc, ShowNextLoc, ShowNextLoc, NoState, NoState]);
        for _ in 0..8 {
            g.intermission_ticker();
        }
        assert_eq!(g.action, GameAction::Nothing);
        g.intermission_ticker();
        assert_eq!(g.action, GameAction::WorldDone);
    }
}

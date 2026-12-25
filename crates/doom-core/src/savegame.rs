//! Saved games (`p_saveg.c`, and `G_DoSaveGame` and `G_DoLoadGame` in
//! `g_game.c`). Only what the menu has to know about them is ported yet.

use crate::game::{Game, GameAction};

/// How many games the menu shows.
pub const SAVESLOTS: usize = 6;
/// The files that a command can name: a demo has eight.
pub const SAVEFILES: usize = 8;
/// The length of a name, with its end.
pub const SAVESTRINGSIZE: usize = 24;

/// What is in a file.
#[derive(Debug, Clone)]
pub struct Save {
    pub description: String,
}

impl Game {
    /// `G_SaveGame`: the next command says it, and the tic after that does it.
    pub(crate) fn save_game(&mut self, slot: usize, description: String) {
        self.save_slot = slot;
        self.save_description = description;
        self.input.send_save();
    }

    /// `G_LoadGame`
    pub(crate) fn load_game(&mut self, slot: usize) {
        self.load_slot = slot;
        self.action = GameAction::LoadGame;
    }
}

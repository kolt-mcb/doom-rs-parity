//! Mode `snd`: sound effects and music without the game (`probe_snd` in
//! `ref/headless/main.c`). The sound effects are not ported yet.

use crate::{case::Case, fnv, oplmusic::Music, wad::Wad, Failure, LoadWad};
use std::fmt::Write;

const SAMPLES_PER_TIC: usize = 1260;
/// The music volume that the game sets when it starts.
const START_VOLUME: u8 = 8 * 8;

pub(crate) fn run(case: &Case, load: LoadWad) -> Result<String, Failure> {
    let iwad = case
        .first("iwad")
        .ok_or_else(|| Failure::Bad("the case names no iwad".into()))?;
    let wad = load(iwad).and_then(Wad::new).map_err(Failure::Bad)?;
    let genmidi = wad.lump_by_name("GENMIDI").map_err(Failure::Bad)?;
    let mut music = Music::new(&genmidi);
    music.set_volume(START_VOLUME);

    let mut out = String::new();
    for line in &case.lines {
        let bad = || Failure::Bad(format!("bad snd directive: {line}"));
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["song", name, looping] => {
                let looping: i32 = looping.parse().map_err(|_| bad())?;
                if music.is_playing() {
                    music.stop_song();
                }
                let song = match wad.check_num_for_name(name) {
                    Some(n) => music.register_song(&wad.lump(n).map_err(Failure::Bad)?),
                    None => None,
                };
                let _ = writeln!(out, "song {name} {}", u8::from(song.is_some()));
                if let Some(song) = song {
                    music.play_song(song, looping != 0);
                }
            }
            ["musvol", volume] => {
                let volume = volume.parse().ok().filter(|v| *v <= 127).ok_or_else(bad)?;
                music.set_volume(volume);
            }
            ["pause"] => music.pause(),
            ["resume"] => music.resume(),
            ["mix", tics] => {
                let tics: u32 = tics.parse().map_err(|_| bad())?;
                for _ in 0..tics {
                    let mut pcm = [0i16; SAMPLES_PER_TIC * 2];
                    music.mix(&mut pcm);
                    let hash = pcm.iter().fold(fnv::INIT, |h, s| fnv::fnv(h, &s.to_le_bytes()));
                    let _ = writeln!(out, "A {hash:016x}");
                }
                // Which of the 16 sound effect channels are playing.
                out.push_str("0000000000000000\n");
            }
            ["play" | "params" | "stop", ..] => {
                return Err(Failure::NotImplemented("snd (sound effects)"));
            }
            // The reference passes over other lines.
            _ => {}
        }
    }
    out.push_str("END ok\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str) -> Result<Vec<u8>, String> {
        let path = format!("{}/../../wads/{name}.wad", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(&path).map_err(|e| format!("{path}: {e}"))
    }

    // The expected hashes are of what `refdoom snd` writes for the same case.

    #[test]
    fn mus_songs_volume_and_pause() {
        let case = "iwad doom1\nmix 1\nsong D_E1M1 1\nmix 40\npause\nmix 5\nmusvol 90\n\
            resume\nmix 30\nsong NOTHERE 0\nmix 2\nsong D_INTROA 0\nmix 60\n";
        let out = run(&Case::parse(case), &load).unwrap();
        assert_eq!(fnv::fnv(fnv::INIT, out.as_bytes()), 0xb6de_4fa7_8283_7606);
    }

    #[test]
    fn midi_song() {
        let case = "iwad freedoom2\nsong D_DM2TTL 1\nmusvol 127\nmix 80\npause\nmix 7\n\
            resume\nmix 200\n";
        let out = run(&Case::parse(case), &load).unwrap();
        assert_eq!(fnv::fnv(fnv::INIT, out.as_bytes()), 0x3866_4928_75c2_18b7);
    }

    #[test]
    fn refuses_bad_directives() {
        for line in ["musvol 128", "musvol -1", "mix x", "song D_E1M1 yes"] {
            let case = Case::parse(&format!("iwad doom1\n{line}\n"));
            assert!(matches!(run(&case, &load), Err(Failure::Bad(_))), "{line}");
        }
    }
}

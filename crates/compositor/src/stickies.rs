//! The notes of the Notes app on the desk's layer.
//!
//! A note is a window whose app id is `glove.Notes.<n>`. It lies above the wallpaper and
//! the icons of the desk and under every other window, even with the keyboard on it; it
//! stays where it was left (Glove keeps the place of each note: the monitor and the place on
//! it) and is the same on every virtual desk. The notes that were on the desk come back by
//! themselves when the session starts.
//!
//! What is stored, in `~/.local/share/glove/notes/`:
//! - `places`: a line a note, `<n> <monitor> <x> <y>` (the place counted from the corner of
//!   that monitor), written by Glove;
//! - `<n>.meta`: written by the app (`visible=1`: the note is on the desk).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use smithay::desktop::Window;
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::shell::note_id;
use crate::state::Glove;

/// The radius of the corners of a note's sheet (points).
pub const NOTE_RADIUS: f64 = 8.0;

/// Where a note was left: the monitor's name and the place counted from its corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub output: String,
    pub x: i32,
    pub y: i32,
}

/// Which windows to raise, in this order, so that every note ends under every other window:
/// `notes[i]` says whether the i-th window of the pile (from the bottom) is a note. `None`:
/// the pile is already right. The notes keep their order among themselves, and so do the others.
pub fn sink_order(notes: &[bool]) -> Option<Vec<usize>> {
    let first_other = notes.iter().position(|n| !*n)?;
    // Right as it is: no note above a window that is not one.
    if !notes[first_other..].iter().any(|n| *n) {
        return None;
    }
    Some((0..notes.len()).filter(|i| !notes[*i]).collect())
}

/// The places stored in `text` (a line that cannot be read is skipped).
pub fn parse_places(text: &str) -> HashMap<u32, Place> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let mut f = line.split('\t');
        let (Some(n), Some(output), Some(x), Some(y)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
        let (Ok(n), Ok(x), Ok(y)) = (n.trim().parse(), x.trim().parse(), y.trim().parse()) else { continue };
        if output.is_empty() {
            continue;
        }
        out.insert(n, Place { output: output.to_string(), x, y });
    }
    out
}

/// The text of the `places` file (the notes in order, fields separated by a tab: the name
/// of a monitor can have spaces).
pub fn format_places(places: &HashMap<u32, Place>) -> String {
    let mut ids: Vec<&u32> = places.keys().collect();
    ids.sort();
    ids.iter().map(|n| format!("{n}\t{}\t{}\t{}\n", places[n].output, places[n].x, places[n].y)).collect()
}

/// Where a note of `size` left at `at` (counted from the corner of `area`) goes: the same
/// place, pulled inside `area` when part of it would be out (a smaller monitor).
pub fn fit_in(at: (i32, i32), size: Size<i32, Logical>, area: Rectangle<i32, Logical>, origin: Point<i32, Logical>) -> Point<i32, Logical> {
    let (x, y) = (origin.x + at.0, origin.y + at.1);
    let max_x = (area.loc.x + area.size.w - size.w).max(area.loc.x);
    let max_y = (area.loc.y + area.size.h - size.h).max(area.loc.y);
    (x.clamp(area.loc.x, max_x), y.clamp(area.loc.y, max_y)).into()
}

/// The folder of the notes (`~/.local/share/glove/notes`).
pub fn notes_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"))
        .join("glove/notes")
}

/// Some note in `dir` is on the desk: a `<n>.meta` with `visible=1`, or a note of an older
/// version (a `<n>.txt` with no `.meta` yet: those opened with the app, so they are on the desk).
pub fn any_visible(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    for e in rd.flatten() {
        let p = e.path();
        match p.extension().and_then(|x| x.to_str()) {
            Some("meta") => {
                if std::fs::read_to_string(&p).is_ok_and(|t| t.lines().any(|l| l.trim() == "visible=1")) {
                    return true;
                }
            }
            Some("txt") | Some("rtf") => {
                if !p.with_extension("meta").exists() {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

impl Glove {
    /// Keeps the notes under every other window (called before each frame and after a
    /// window is raised): whatever raised a note (a click on it, its app coming to the
    /// front, a new note) leaves it on the desk's layer.
    pub fn sink_notes(&mut self) {
        let pile: Vec<Window> = self.space.elements().cloned().collect();
        let notes: Vec<bool> = pile.iter().map(|w| note_id(w).is_some()).collect();
        let Some(order) = sink_order(&notes) else { return };
        for i in order {
            // Only the order changes: which window is active stays as it is.
            self.space.raise_element(&pile[i], false);
        }
        self.dirty = true;
    }

    fn note_places(&mut self) -> &mut HashMap<u32, Place> {
        self.note_places.get_or_insert_with(|| std::fs::read_to_string(notes_dir().join("places")).map(|t| parse_places(&t)).unwrap_or_default())
    }

    /// Where the note `n` (of `size`) goes when it opens: where it was left. On a monitor
    /// that is not there any more, the same place on the main one, inside its useful area.
    pub fn note_stored_loc(&mut self, n: u32, size: Size<i32, Logical>) -> Option<Point<i32, Logical>> {
        let place = self.note_places().get(&n).cloned()?;
        let rect = self.space.outputs().find(|o| o.name() == place.output).and_then(|o| self.space.output_geometry(o));
        let rect = rect.or_else(|| self.primary().and_then(|o| self.space.output_geometry(o)))?;
        Some(fit_in((place.x, place.y), size, self.work_area_of(rect), rect.loc))
    }

    /// The note was left somewhere (dropped after a drag, or just placed for the first
    /// time): its place is stored.
    pub fn note_moved(&mut self, w: &Window) {
        let Some(n) = note_id(w) else { return };
        let Some(loc) = self.space.element_location(w) else { return };
        let size = w.geometry().size;
        let center: Point<f64, Logical> = ((loc.x + size.w / 2) as f64, (loc.y + size.h / 2) as f64).into();
        // The monitor under the middle of the note (or the main one, if it hangs out of all).
        let out = self.space.outputs().find(|o| self.space.output_geometry(o).is_some_and(|g| g.to_f64().contains(center))).or_else(|| self.primary()).cloned();
        let Some(out) = out else { return };
        let Some(g) = self.space.output_geometry(&out) else { return };
        let place = Place { output: out.name(), x: loc.x - g.loc.x, y: loc.y - g.loc.y };
        if self.note_places().get(&n) == Some(&place) {
            return;
        }
        self.note_places().insert(n, place);
        self.save_note_places();
    }

    /// The places of the notes that are gone (deleted in the app) go too, and the file is
    /// written (a temporary file, then renamed: never half a file).
    fn save_note_places(&mut self) {
        let dir = notes_dir();
        let places = self.note_places();
        places.retain(|n, _| ["rtf", "txt", "meta"].iter().any(|x| dir.join(format!("{n}.{x}")).exists()));
        let text = format_places(places);
        let _ = std::fs::create_dir_all(&dir);
        let tmp = dir.join("places.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, dir.join("places"));
        }
    }

    /// The session started: the notes that were on the desk come back (the app opens only
    /// those and ends by itself when there is none).
    pub fn restore_notes(&mut self) {
        if any_visible(&notes_dir()) {
            self.spawn("glove-notes restore");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pile after `sink_order` is applied (each raised window goes to the top, in order).
    fn sunk(notes: &[bool]) -> Vec<(usize, bool)> {
        let mut pile: Vec<(usize, bool)> = notes.iter().copied().enumerate().collect();
        if let Some(order) = sink_order(notes) {
            for i in order {
                let k = pile.iter().position(|p| p.0 == i).unwrap();
                let w = pile.remove(k);
                pile.push(w);
            }
        }
        pile
    }

    #[test]
    fn notes_end_under_the_windows() {
        // Nothing to do: no windows, only notes, only windows, notes already under.
        for right in [&[][..], &[true, true], &[false, false], &[true, true, false, false]] {
            assert_eq!(sink_order(right), None, "{right:?}");
        }
        // A note clicked (raised to the top) over a window covering it: the window ends above.
        assert_eq!(sunk(&[false, true]), [(1, true), (0, false)]);
        // Mixed: the notes go under in their own order, the windows keep theirs.
        assert_eq!(sunk(&[true, false, true, false, true]), [(0, true), (2, true), (4, true), (1, false), (3, false)]);
        // Whatever the pile, afterwards no note is above a window.
        for bits in 0u32..64 {
            let notes: Vec<bool> = (0..6).map(|i| bits >> i & 1 == 1).collect();
            let pile = sunk(&notes);
            let first_window = pile.iter().position(|p| !p.1).unwrap_or(pile.len());
            assert!(pile[first_window..].iter().all(|p| !p.1), "{notes:?} -> {pile:?}");
            assert_eq!(pile.len(), 6);
        }
    }

    #[test]
    fn places_are_kept() {
        let mut places = HashMap::new();
        places.insert(7, Place { output: "eDP-1".into(), x: 40, y: 300 });
        places.insert(2, Place { output: "Dell U2720Q (HDMI-A-1)".into(), x: -12, y: 0 });
        let text = format_places(&places);
        assert_eq!(text, "2\tDell U2720Q (HDMI-A-1)\t-12\t0\n7\teDP-1\t40\t300\n");
        assert_eq!(parse_places(&text), places);
        // A line that cannot be read is skipped; the others stay.
        let broken = "x\teDP-1\t1\t2\n3\teDP-1\t5\n\n4\t\t1\t1\n9\teDP-1\t10\t20\ngarbage";
        let got = parse_places(broken);
        assert_eq!(got.len(), 1);
        assert_eq!(got[&9], Place { output: "eDP-1".into(), x: 10, y: 20 });
        assert!(parse_places("").is_empty());
    }

    #[test]
    fn a_note_opens_where_it_was_left() {
        let size: Size<i32, Logical> = (260, 220).into();
        let area = Rectangle::new((0, 22).into(), (1280, 700).into());
        // Inside the area: exactly the same place.
        assert_eq!(fit_in((900, 400), size, area, (0, 0).into()), Point::from((900, 400)));
        // On the second monitor (its corner at 1280, 0).
        let second = Rectangle::new((1280, 0).into(), (1920, 1080).into());
        assert_eq!(fit_in((100, 50), size, second, (1280, 0).into()), Point::from((1380, 50)));
        // Left on a bigger monitor that is gone: pulled inside the one there is.
        assert_eq!(fit_in((1700, 900), size, area, (0, 0).into()), Point::from((1020, 502)));
        assert_eq!(fit_in((-50, 0), size, area, (0, 0).into()), Point::from((0, 22)));
    }

    #[test]
    fn notes_on_the_desk_are_found() {
        let dir = std::env::temp_dir().join(format!("glove-stickies-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!any_visible(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!any_visible(&dir));
        // A note closed with the × is kept, off the desk.
        std::fs::write(dir.join("1.rtf"), "{\\rtf1}").unwrap();
        std::fs::write(dir.join("1.meta"), "visible=0\nwidth=260\n").unwrap();
        assert!(!any_visible(&dir));
        std::fs::write(dir.join("2.rtf"), "{\\rtf1}").unwrap();
        std::fs::write(dir.join("2.meta"), "width=260\nvisible=1\n").unwrap();
        assert!(any_visible(&dir));
        // A note of an older version (text only, no meta): it is on the desk.
        std::fs::remove_file(dir.join("2.meta")).unwrap();
        std::fs::remove_file(dir.join("2.rtf")).unwrap();
        std::fs::write(dir.join("3.txt"), "milk").unwrap();
        assert!(any_visible(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

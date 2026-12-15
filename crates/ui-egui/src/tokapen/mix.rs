//! Work entirely in palette space. No pointers to a drawing or application session.
#[cfg(test)]
mod tests {
    use super::{Command::*, blend};
    use crate::tokapen::{
        model::{Kit, Pen},
        screen::COLORS,
    };

    #[test]
    fn blend_is_symmetric_and_rounds_halves_up_without_overflow() {
        for a in COLORS {
            assert_eq!(blend(a, a), a);
            for b in COLORS {
                assert_eq!(blend(a, b), blend(b, a));
            }
        }
        assert_eq!(blend([255, 0, 127], [0, 255, 255]), [128, 128, 191]);
    }

    #[test]
    fn applying_a_mix_leaves_the_art_and_undo_stack_alone() {
        let mut app = crate::PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
        let mut kit = Kit::default();
        kit.apply(&mut app).unwrap();
        let before = app.session.active().unwrap();
        let revision = before.revision;
        let original = before.doc.clone();
        let undo = before.history.can_undo();
        let old_color = app.session.tools.foreground;
        for command in [Start, Pick(0), Pick(3), Cancel, Start, Pick(0), Pick(3), Accept] {
            if kit.mix(command) {
                kit.apply(&mut app).unwrap();
            } else {
                assert_eq!(app.session.tools.foreground, old_color);
            }
            let after = app.session.active().unwrap();
            assert_eq!(after.revision, revision);
            assert_eq!(after.history.can_undo(), undo);
            assert!(std::sync::Arc::ptr_eq(&original, &after.doc));
        }
        assert_ne!(app.session.tools.foreground, old_color);
    }

    #[test]
    fn only_accepting_a_pair_changes_the_drawing_color() {
        let mut kit = Kit::default();
        kit.select(Pen::Star);
        kit.set_width(2);
        kit.select(Pen::Eraser);
        for cmd in [Start, Pick(0), Accept, Pick(3)] {
            assert!(!kit.mix(cmd));
            assert_eq!(kit.pen, Pen::Eraser);
            assert_eq!(kit.rgb(), COLORS[3]);
        }
        let result = blend(COLORS[0], COLORS[3]);
        assert_eq!(kit.mixer.preview(), Some(result));
        assert!(kit.mix(Accept));
        assert_eq!((kit.pen, kit.width(), kit.rgb()), (Pen::Star, 2, result));
        assert!(!kit.mixing());
        for cmd in [Start, Pick(1), Pick(2), Cancel, Accept] {
            assert!(!kit.mix(cmd));
            assert_eq!(kit.rgb(), result);
        }
        kit.color(55);
        assert_eq!(kit.rgb(), COLORS[55]);
        assert!(kit.mixed.is_none());
    }
}

use super::{model::Kit, screen::COLORS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Start,
    Pick(usize),
    Accept,
    Cancel,
}

#[derive(Clone, Copy, Default)]
pub(super) enum Mixer {
    #[default]
    Closed,
    Empty,
    First(usize),
    Pair(usize, usize),
}

fn blend(a: [u8; 3], b: [u8; 3]) -> [u8; 3] {
    std::array::from_fn(|i| (u16::from(a[i]) + u16::from(b[i])).div_ceil(2) as u8)
}

impl Mixer {
    pub fn preview(self) -> Option<[u8; 3]> {
        match self {
            Self::Pair(a, b) => Some(blend(COLORS[a], COLORS[b])),
            _ => None,
        }
    }

    pub fn picks(self) -> [Option<usize>; 2] {
        match self {
            Self::Pair(a, b) => [Some(a), Some(b)],
            Self::First(a) => [Some(a), None],
            _ => [None, None],
        }
    }
}

impl Kit {
    pub(super) fn mixing(&self) -> bool {
        !matches!(self.mixer, Mixer::Closed)
    }

    pub(super) fn rgb(&self) -> [u8; 3] {
        self.mixed.unwrap_or_else(|| COLORS[self.shade])
    }

    /// Notify the caller only when the real brush needs a new foreground.
    pub(super) fn mix(&mut self, command: Command) -> bool {
        match command {
            Command::Start => self.mixer = Mixer::Empty,
            Command::Cancel => self.mixer = Mixer::Closed,
            Command::Pick(i) if i < COLORS.len() => {
                self.mixer = match self.mixer {
                    Mixer::Closed => Mixer::Closed,
                    Mixer::Empty => Mixer::First(i),
                    Mixer::First(a) | Mixer::Pair(a, _) => Mixer::Pair(a, i),
                };
            }
            Command::Pick(_) => (),
            Command::Accept => {
                let Some(rgb) = self.mixer.preview() else { return false };
                self.mixer = Mixer::Closed;
                self.color(self.shade);
                self.mixed = Some(rgb);
                return true;
            }
        }
        false
    }
}

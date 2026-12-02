//! Retro audio (10.5, optional): one-shot blips, the engine rumble and the two-tone heartbeat.
//!
//! The `assets/sound/*.wav` files are tiny synthesized samples (see the repo history or a
//! Python one-off; all are mono 16-bit 44100 Hz). Everything here is best-effort: without a
//! sound device, or with a missing/undecodable file, the game plays silently and never panics.
//!
//! The GUI plays what the physics thread observed: fire/rock/crash/saucer blips from
//! [`SoundCue`], a looping engine rumble while `snapshot.thrusting`, and the classic
//! heartbeat whose tempo comes from `heartbeat_period(rocks, wave)`.

use std::{
    cell::Cell,
    io::Cursor,
    path::{Path, PathBuf},
};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, mixer::Mixer, source::Source};

use crate::physics_thread::SoundCue;

/// One-shot volumes (the WAVs themselves are normalized to 0.92; 0 = silent..1 = loud).
const FIRE_VOLUME: f32 = 0.4;
const BREAK_VOLUME: f32 = 0.55;
const CRASH_VOLUME: f32 = 0.7;
const SAUCER_VOLUME: f32 = 0.5;
const BEAT_VOLUME: f32 = 0.6;
/// The thrust loop's volume while the engine is on (its player is set to 0 the rest of the time).
const THRUST_VOLUME: f32 = 0.35;

/// The WAV files [`Audio::probe`] loads, as `assets/sound/` names (order is the test's claim).
const SOUND_FILES: [&str; 7] = [
    "fire.wav",
    "break.wav",
    "crash.wav",
    "saucer.wav",
    "beat-1.wav",
    "beat-2.wav",
    "thrust.wav",
];

/// Where the synthesized samples live: next to the executable (bundled) or in the crate.
#[must_use]
pub fn sounds_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?.to_path_buf();
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut roots = vec![crate_dir.join("assets").join("sound")];
    roots.push(exe_dir.join("assets").join("sound"));
    roots.into_iter().find(|dir| dir.is_dir())
}

/// The seconds between heartbeat pulses: slower with more rocks, faster in higher waves.
#[must_use]
pub fn heartbeat_period(rocks: u32, wave: u32) -> f32 {
    let raw = (rocks as f32 * 0.5 + 0.5) / (wave as f32 * 0.8 + 0.8);
    raw.clamp(0.25, 3.0)
}

/// The sounds, decoded on demand from bytes kept in memory.
#[derive(Default)]
struct Samples {
    fire: Option<Vec<u8>>,
    rock: Option<Vec<u8>>,
    crash: Option<Vec<u8>>,
    saucer: Option<Vec<u8>>,
    beat_low: Option<Vec<u8>>,
    beat_high: Option<Vec<u8>>,
    thrust: Option<Vec<u8>>,
}

impl Samples {
    /// Loads every WAV from `dir`; a missing or unreadable file stays `None` (silent).
    fn load(dir: &Path) -> Self {
        fn read(dir: &Path, name: &str) -> Option<Vec<u8>> {
            std::fs::read(dir.join(name)).ok()
        }
        Self {
            fire: read(dir, SOUND_FILES[0]),
            rock: read(dir, SOUND_FILES[1]),
            crash: read(dir, SOUND_FILES[2]),
            saucer: read(dir, SOUND_FILES[3]),
            beat_low: read(dir, SOUND_FILES[4]),
            beat_high: read(dir, SOUND_FILES[5]),
            thrust: read(dir, SOUND_FILES[6]),
        }
    }

    /// Fire-and-forget one-shot at `volume` on the device mixer.
    fn play(mixer: &Mixer, bytes: &Option<Vec<u8>>, volume: f32) {
        if let Some(bytes) = bytes
            && let Ok(source) = Decoder::new(Cursor::new(bytes.clone()))
        {
            mixer.add(source.amplify(volume));
        }
    }
}

/// The audio output: the shared device mixer, the engine's looping player and the samples.
pub struct Audio {
    /// Held for the lifetime of the game; everything plays through its mixer.
    device: Option<MixerDeviceSink>,
    /// The thrust sample on repeat; its volume goes to 0 when the engine is off.
    thrust: Option<Player>,
    samples: Samples,
    /// Whether the rumble is currently audible (so `set_thrust` is cheap).
    thrust_on: Cell<bool>,
    /// Which of the two heartbeat tones is next (the classic alternating pair).
    next_beat_low: Cell<bool>,
}

impl Audio {
    /// Opens the default output device and loads the WAVs. On failure the game stays silent.
    #[must_use]
    pub fn probe() -> Self {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(device) => {
                let samples = sounds_dir()
                    .map(|dir| Samples::load(&dir))
                    .unwrap_or_default();
                let thrust = samples.thrust.as_ref().and_then(|bytes| {
                    let source = Decoder::new(Cursor::new(bytes.clone()))
                        .ok()?
                        .repeat_infinite();
                    let player = Player::connect_new(device.mixer());
                    player.append(source);
                    player.set_volume(0.0);
                    Some(player)
                });
                Self {
                    device: Some(device),
                    thrust,
                    samples,
                    thrust_on: Cell::new(false),
                    next_beat_low: Cell::new(true),
                }
            }
            // No sound card / no permission: a silent game is better than a crash.
            Err(_) => Self::silent(),
        }
    }

    #[must_use]
    fn silent() -> Self {
        Self {
            device: None,
            thrust: None,
            samples: Samples::default(),
            thrust_on: Cell::new(false),
            next_beat_low: Cell::new(true),
        }
    }

    /// Plays the frame's one-shot cues (a cue that repeats is played again, as wanted).
    pub fn apply_cues(&self, cue: SoundCue) {
        self.with_device(|mixer| {
            if cue.fired {
                Samples::play(mixer, &self.samples.fire, FIRE_VOLUME);
            }
            if cue.rock_broke {
                Samples::play(mixer, &self.samples.rock, BREAK_VOLUME);
            }
            if cue.ship_crashed {
                Samples::play(mixer, &self.samples.crash, CRASH_VOLUME);
            }
            if cue.saucer_destroyed {
                Samples::play(mixer, &self.samples.saucer, SAUCER_VOLUME);
            }
        });
    }

    /// Keeps the engine rumble audible exactly while the engine is on.
    pub fn set_thrust(&self, on: bool) {
        if self.thrust_on.get() != on {
            self.thrust_on.set(on);
            if let Some(player) = &self.thrust {
                player.set_volume(if on { THRUST_VOLUME } else { 0.0 });
            }
        }
    }

    /// One heartbeat pulse, alternating low and high like the arcade cabinet.
    pub fn beat(&self) {
        self.with_device(|mixer| {
            let (sample, next) = match self.next_beat_low.get() {
                true => (&self.samples.beat_low, false),
                false => (&self.samples.beat_high, true),
            };
            self.next_beat_low.set(next);
            Samples::play(mixer, sample, BEAT_VOLUME);
        });
    }

    fn with_device(&self, play: impl FnOnce(&Mixer)) {
        if let Some(device) = &self.device {
            play(device.mixer());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heartbeat_is_fast_with_few_rocks_and_slow_with_many() {
        assert!(heartbeat_period(11, 1) > heartbeat_period(4, 1));
        assert!(heartbeat_period(4, 1) > heartbeat_period(4, 8));
        assert!(
            heartbeat_period(0, 1) >= 0.25,
            "never faster than the clamp"
        );
        assert!(
            heartbeat_period(11, 1) <= 3.0,
            "never slower than the clamp"
        );
        assert!(heartbeat_period(11, 100) >= 0.25, "high waves stay clamped");
    }

    #[test]
    fn every_wav_asset_the_audio_wants_exists_in_the_crate() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("sound");
        assert!(dir.is_dir(), "missing {}", dir.display());
        for name in SOUND_FILES {
            let file = dir.join(name);
            assert!(file.is_file(), "missing {}", file.display());
            assert!(
                std::fs::read(&file).is_ok_and(|bytes| bytes.len() > 400),
                "{} is not a real sample",
                name
            );
        }
    }
}

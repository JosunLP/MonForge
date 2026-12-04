//! Procedurally synthesised sound effects and music.
//!
//! The prototype ships no audio files: all sounds are generated as 16-bit
//! PCM WAV data at startup with integer arithmetic. This proves the audio
//! path (decoding, mixing, output device, suspend/resume) on every
//! platform without third-party assets.

use crate::session::{Presented, Session};
use bevy::audio::{AudioSink, AudioSinkPlayback, Volume};
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use monforge_battle::BattleEvent;

const RATE: u32 = 22_050;

#[derive(Clone, Copy)]
enum Wave {
    Square,
    Triangle,
    Noise,
}

/// One note: frequency in Hz (0 = rest) and duration in milliseconds.
type Note = (u32, u32);

/// Renders notes into a mono 16-bit WAV file.
fn synth(notes: &[Note], wave: Wave, volume: i32) -> Vec<u8> {
    let mut samples: Vec<i16> = Vec::new();
    let mut noise: u32 = 0x1234_5678;
    for &(hz, ms) in notes {
        let n = RATE * ms / 1000;
        let period = RATE.checked_div(hz).map_or(1, |p| p.max(2));
        for i in 0..n {
            if hz == 0 {
                samples.push(0);
                continue;
            }
            let phase = i % period;
            let raw: i32 = match wave {
                Wave::Square => {
                    if phase < period / 2 {
                        1000
                    } else {
                        -1000
                    }
                }
                Wave::Triangle => {
                    let half = period / 2;
                    let p = phase as i32;
                    let h = half.max(1) as i32;
                    if phase < half {
                        -1000 + 2000 * p / h
                    } else {
                        1000 - 2000 * (p - h) / h
                    }
                }
                Wave::Noise => {
                    noise ^= noise << 13;
                    noise ^= noise >> 17;
                    noise ^= noise << 5;
                    (noise % 2001) as i32 - 1000
                }
            };
            // Short attack, linear release.
            let attack = (i as i32 * 20).min(1000);
            let release = ((n - i) as i32 * 1000 / n.max(1) as i32).min(1000);
            let env = attack.min(release.max(200));
            samples.push((raw * volume / 1000 * env / 1000) as i16);
        }
    }
    wav(&samples)
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    Select,
    Hit,
    SuperHit,
    Faint,
    Heal,
    Capture,
    LevelUp,
    Victory,
}

#[derive(Resource)]
pub struct Sounds {
    sfx: Vec<(Sfx, Handle<AudioSource>)>,
}

/// Plays a sound effect.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySfx(pub Sfx);

#[derive(Component)]
struct Music;

fn source(bytes: Vec<u8>) -> AudioSource {
    AudioSource {
        bytes: bytes.into(),
    }
}

fn setup(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    use Wave::*;
    let defs: [(Sfx, Vec<Note>, Wave, i32); 8] = [
        (Sfx::Select, vec![(988, 35)], Square, 250),
        (Sfx::Hit, vec![(0, 5), (1, 90)], Noise, 500),
        (Sfx::SuperHit, vec![(1, 60), (0, 15), (1, 110)], Noise, 650),
        (
            Sfx::Faint,
            vec![(440, 90), (330, 90), (220, 120), (110, 220)],
            Square,
            300,
        ),
        (
            Sfx::Heal,
            vec![(523, 70), (659, 70), (784, 70), (1047, 140)],
            Triangle,
            500,
        ),
        (
            Sfx::Capture,
            vec![(392, 50), (0, 120), (392, 50), (0, 120), (784, 160)],
            Square,
            300,
        ),
        (
            Sfx::LevelUp,
            vec![(523, 90), (659, 90), (784, 90), (1047, 260)],
            Square,
            280,
        ),
        (
            Sfx::Victory,
            vec![(784, 120), (784, 120), (784, 120), (1047, 400)],
            Square,
            280,
        ),
    ];
    let sfx = defs
        .into_iter()
        .map(|(k, notes, wave, vol)| (k, sources.add(source(synth(&notes, wave, vol)))))
        .collect();
    // A short original loop (C major / A minor progression).
    let melody: Vec<Note> = [
        262, 330, 392, 330, 220, 262, 330, 262, 175, 220, 262, 220, 196, 247, 294, 247,
    ]
    .iter()
    .flat_map(|hz| [(*hz, 220), (0, 30)])
    .collect();
    let music = sources.add(source(synth(&melody, Triangle, 220)));
    commands.spawn((
        AudioPlayer::new(music),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(MUSIC_LEVEL)),
        Music,
    ));
    commands.insert_resource(Sounds { sfx });
}

/// Base music level before the player's volume setting.
const MUSIC_LEVEL: f32 = 0.35;

/// Linear gain for a volume setting in percent.
fn gain(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

fn play(
    mut commands: Commands,
    mut requests: MessageReader<PlaySfx>,
    sounds: Res<Sounds>,
    session: Option<Res<Session>>,
) {
    let percent = session.map_or(100, |s| s.settings.effects_volume);
    for PlaySfx(kind) in requests.read() {
        if percent == 0 {
            continue;
        }
        if let Some((_, handle)) = sounds.sfx.iter().find(|(k, _)| k == kind) {
            commands.spawn((
                AudioPlayer::new(handle.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain(percent))),
            ));
        }
    }
}

/// Follows the music volume setting.
fn music_volume(session: Option<Res<Session>>, mut music: Query<&mut AudioSink, With<Music>>) {
    let percent = session.map_or(100, |s| s.settings.music_volume);
    let wanted = Volume::Linear(MUSIC_LEVEL * gain(percent));
    for mut sink in &mut music {
        if sink.volume() != wanted {
            sink.set_volume(wanted);
        }
    }
}

fn event_sounds(mut presented: MessageReader<Presented>, mut out: MessageWriter<PlaySfx>) {
    for Presented(e) in presented.read() {
        let sfx = match e {
            BattleEvent::Damaged { effectiveness, .. } if effectiveness.is_super_effective() => {
                Sfx::SuperHit
            }
            BattleEvent::Damaged { .. } => Sfx::Hit,
            BattleEvent::Fainted { .. } => Sfx::Faint,
            BattleEvent::Healed { .. } | BattleEvent::Revived { .. } => Sfx::Heal,
            BattleEvent::CaptureAttempt { .. } => Sfx::Capture,
            BattleEvent::LevelUp { .. } => Sfx::LevelUp,
            BattleEvent::BattleEnded { .. } => Sfx::Victory,
            _ => continue,
        };
        out.write(PlaySfx(sfx));
    }
}

/// Pauses music while the app is in the background (mobile lifecycle).
fn lifecycle(mut events: MessageReader<AppLifecycle>, music: Query<&AudioSink, With<Music>>) {
    for e in events.read() {
        for sink in &music {
            match e {
                AppLifecycle::WillSuspend | AppLifecycle::Suspended => sink.pause(),
                AppLifecycle::WillResume | AppLifecycle::Running => sink.play(),
                AppLifecycle::Idle => {}
            }
        }
    }
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySfx>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (event_sounds, play, lifecycle, music_volume).chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wav_header_is_valid() {
        let bytes = super::synth(&[(440, 100)], super::Wave::Square, 500);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        let samples = super::RATE / 10;
        assert_eq!(bytes.len(), 44 + 2 * samples as usize);
        // Not silent.
        assert!(bytes[44..].iter().any(|b| *b != 0));
    }
}

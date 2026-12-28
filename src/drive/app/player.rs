use std::io::Cursor;
use std::time::Duration;

pub struct Audio {
    pub entry: String,
    device: Option<Session>,
    pub total: Option<Duration>,
    pub failed: Option<String>,
}

struct Session {
    player: rodio::Player,
    _sink: rodio::MixerDeviceSink,
}

impl Audio {
    pub fn open(entry: String, bytes: &[u8], level: f32, muted: bool) -> Self {
        let mut audio = Self {
            entry,
            device: None,
            total: None,
            failed: None,
        };
        let sink = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(sink) => sink,
            Err(e) => {
                audio.failed = Some(e.to_string());
                return audio;
            }
        };
        let source = match decode(bytes) {
            Ok(source) => source,
            Err(e) => {
                audio.failed = Some(e);
                return audio;
            }
        };
        audio.total = rodio::Source::total_duration(&source);
        let player = rodio::Player::connect_new(sink.mixer());
        player.pause();
        player.set_volume(if muted { 0.0 } else { level.clamp(0.0, 1.0) });
        player.append(source);
        audio.device = Some(Session {
            player,
            _sink: sink,
        });
        audio
    }

    pub fn playing(&self) -> bool {
        self.device
            .as_ref()
            .is_some_and(|s| !s.player.is_paused() && !s.player.empty())
    }

    pub fn ended(&self) -> bool {
        self.device.as_ref().is_some_and(|s| s.player.empty())
    }

    pub fn toggle(&self) {
        let Some(session) = self.device.as_ref() else {
            return;
        };
        if session.player.is_paused() {
            session.player.play();
        } else {
            session.player.pause();
        }
    }

    pub fn position(&self) -> Duration {
        self.device
            .as_ref()
            .map_or(Duration::ZERO, |s| s.player.get_pos())
    }

    pub fn set_volume(&self, level: f32, muted: bool) {
        if let Some(session) = self.device.as_ref() {
            session
                .player
                .set_volume(if muted { 0.0 } else { level.clamp(0.0, 1.0) });
        }
    }

    pub fn seek(&mut self, bytes: &[u8], to: Duration) {
        let to = self.total.map_or(to, |total| to.min(total));
        let Some(session) = self.device.as_mut() else {
            return;
        };
        if session.player.empty() {
            match decode(bytes) {
                Ok(source) => session.player.append(source),
                Err(_) => return,
            }
        }
        let _ = session.player.try_seek(to);
    }

    pub fn skip(&mut self, bytes: &[u8], seconds: f32) {
        let to = target(self.position(), seconds, self.total);
        self.seek(bytes, to);
    }
}

fn decode(bytes: &[u8]) -> Result<rodio::Decoder<Cursor<Vec<u8>>>, String> {
    rodio::Decoder::builder()
        .with_data(Cursor::new(bytes.to_vec()))
        .with_byte_len(bytes.len() as u64)
        .with_seekable(true)
        .with_coarse_seek(true)
        .build()
        .map_err(|e| e.to_string())
}

fn target(played: Duration, seconds: f32, total: Option<Duration>) -> Duration {
    let seconds = (played.as_secs_f32() + seconds).max(0.0);
    let seconds = total.map_or(seconds, |total| seconds.min(total.as_secs_f32()));
    Duration::from_secs_f32(seconds)
}

pub fn clock(duration: Duration) -> String {
    let secs = duration.as_secs();
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

//! Аудио-эффекты: 5-полосный эквалайзер и нормализация громкости.
//!
//! Эквалайзер — набор peaking-фильтров (RBJ biquad) на каждый канал.
//! Нормализация — встроенный Automatic Gain Control из rodio: он поднимает
//! тихие места и приглушает перегруженные, не требуя предварительного скана.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::source::{AutomaticGainControlSettings, SeekError};
use rodio::Source;

use crate::settings::Settings;

const BAND_FREQS: [f32; 5] = [80.0, 250.0, 1000.0, 4000.0, 12000.0];
const BAND_Q: f32 = 0.9;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioFx {
    pub eq_enabled: bool,
    pub eq_bands: [f32; 5],
    pub normalization: bool,
}

impl Default for AudioFx {
    fn default() -> Self {
        Self {
            eq_enabled: false,
            eq_bands: [0.0; 5],
            normalization: false,
        }
    }
}

impl From<&Settings> for AudioFx {
    fn from(settings: &Settings) -> Self {
        Self {
            eq_enabled: settings.eq_enabled && !settings.normalization,
            eq_bands: settings.eq_bands,
            normalization: settings.normalization,
        }
    }
}

impl AudioFx {
    pub fn agc_settings() -> AutomaticGainControlSettings {
        AutomaticGainControlSettings {
            target_level: 0.9,
            attack_time: Duration::from_secs(2),
            release_time: Duration::from_millis(250),
            absolute_max_gain: 4.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn peaking(sample_rate: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.01 {
            return Self::identity();
        }

        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate.max(1.0);
        let cos = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;

        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

pub struct EqSource<S> {
    input: S,
    filters: Vec<Vec<Biquad>>,
    channels: usize,
    position: usize,
}

impl<S: Source<Item = f32>> EqSource<S> {
    pub fn new(input: S, bands: [f32; 5]) -> Self {
        let channels = input.channels().get() as usize;
        let sample_rate = input.sample_rate().get() as f32;
        let filters = (0..channels)
            .map(|_| {
                BAND_FREQS
                    .iter()
                    .zip(bands)
                    .map(|(freq, gain)| Biquad::peaking(sample_rate, *freq, BAND_Q, gain))
                    .collect()
            })
            .collect();

        Self {
            input,
            filters,
            channels: channels.max(1),
            position: 0,
        }
    }
}

impl<S: Source<Item = f32>> Iterator for EqSource<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.input.next()?;
        let channel = self.position % self.channels;
        self.position = self.position.wrapping_add(1);

        let mut value = sample;
        if let Some(filters) = self.filters.get_mut(channel) {
            for filter in filters {
                value = filter.process(value);
            }
        }

        Some(value.clamp(-1.0, 1.0))
    }
}

impl<S: Source<Item = f32>> Source for EqSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.input.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.input.try_seek(pos)?;
        for channel in &mut self.filters {
            for filter in channel {
                filter.reset();
            }
        }
        self.position = 0;
        Ok(())
    }
}

pub struct TapSource<S> {
    input: S,
    buffer: Arc<Mutex<VecDeque<f32>>>,
    channels: usize,
    index: usize,
}

impl<S: Source<Item = f32>> TapSource<S> {
    pub fn new(input: S, buffer: Arc<Mutex<VecDeque<f32>>>) -> Self {
        let channels = input.channels().get() as usize;
        Self {
            input,
            buffer,
            channels: channels.max(1),
            index: 0,
        }
    }
}

impl<S: Source<Item = f32>> Iterator for TapSource<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.input.next()?;

        if self.index % self.channels == 0 {
            if let Ok(mut buffer) = self.buffer.try_lock() {
                buffer.push_back(sample);
                while buffer.len() > 4096 {
                    buffer.pop_front();
                }
            }
        }
        self.index = self.index.wrapping_add(1);

        Some(sample)
    }
}

impl<S: Source<Item = f32>> Source for TapSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.input.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.input.try_seek(pos)?;
        self.index = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_gain_is_transparent() {
        let mut filter = Biquad::peaking(44100.0, 1000.0, 0.9, 0.0);
        for value in [-0.5, 0.0, 0.3, 0.9] {
            assert!((filter.process(value) - value).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn positive_gain_boosts_band_center() {
        let mut filter = Biquad::peaking(44100.0, 1000.0, 0.9, 6.0);
        let input = (0..2048)
            .map(|i| (2.0 * PI * 1000.0 * i as f32 / 44100.0).sin())
            .collect::<Vec<_>>();

        let mut peak = 0.0f32;
        for sample in input {
            peak = peak.max(filter.process(sample).abs());
        }
        assert!(peak > 1.0);
    }
}

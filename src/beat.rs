//! Потоковая оценка долей. Сетка pulseweave уточняется по атакам звука.
use pulseweave::stream::MeterStream;
use std::collections::VecDeque;

pub struct BeatDetector {
    meter: MeterStream,
    rate: f64,
    samples: u64,
    previous: f32,
    level: f32,
    noise: f32,
    attacks: VecDeque<(f64, f32)>,
    grid: Option<(f64, f64)>,
    last: f64,
    silent: f64,
}

impl BeatDetector {
    pub fn new(rate: u32) -> Self {
        let rate = rate.clamp(8000, 192000);
        Self {
            meter: MeterStream::new(rate as usize).expect("Поддерживаемая частота PCM"),
            rate: rate.into(),
            samples: 0,
            previous: 0.,
            level: 0.,
            noise: 0.,
            attacks: VecDeque::with_capacity(64),
            grid: None,
            last: -1.,
            silent: 0.,
        }
    }

    pub fn reset(&mut self) {
        self.meter.reset();
        self.samples = 0;
        self.previous = 0.;
        self.level = 0.;
        self.noise = 0.;
        self.attacks.clear();
        self.grid = None;
        self.last = -1.;
        self.silent = 0.;
    }

    // Сравниваем атаки на долях, между ними и на соседних долях через одну.
    fn adjust(&self, phase: f64, period: f64) -> (f64, f64) {
        let mut weights = [0.0; 4];
        for &(time, strength) in &self.attacks {
            let half = (time - phase) * 2.0 / period;
            if (half - half.round()).abs() * period < 0.13 {
                weights[(half.round() as i32).rem_euclid(4) as usize] += strength;
            }
        }
        let regular = weights[0] + weights[2];
        let between = weights[1] + weights[3];
        let aligned = (regular + between) / self.attacks.iter().map(|a| a.1).sum::<f32>().max(1e-6);
        if regular > 0.
            && between > regular * 0.68
            && period >= 0.50
            && (period < 0.56 || aligned > 0.92)
        {
            return (phase, period * 0.5);
        }
        if period <= 0.55
            && regular > 0.
            && weights[0].min(weights[2]) < regular * 0.12
            && between < regular * 0.3
            && aligned > 0.88
        {
            return (
                if weights[0] > weights[2] {
                    phase
                } else {
                    phase + period
                },
                period * 2.,
            );
        }
        (phase, period)
    }

    /// На входе блоки моно PCM длиной до 10 мс.
    pub fn push(&mut self, pcm: &[f32]) -> bool {
        if pcm.is_empty() {
            return false;
        }
        let before = self.samples as f64 / self.rate;
        self.samples += pcm.len() as u64;
        let now = self.samples as f64 / self.rate;
        let mut power = 0.;
        for &sample in pcm {
            let x = if sample.is_finite() { sample } else { 0. };
            let high = x - self.previous;
            power += x * x + high * high * 4.;
            self.previous = x;
        }
        let level = (power / pcm.len() as f32).sqrt();
        let delta = (level - self.level).max(0.);
        self.level = level;
        self.noise += (delta - self.noise) * 0.024;
        let threshold = (self.noise * 3.).max(0.0005);
        let attack = delta > threshold && self.attacks.back().is_none_or(|a| now - a.0 > 0.095);
        if attack {
            self.attacks
                .push_back((now, attack_gain(delta, self.noise)));
        }
        while self.attacks.front().is_some_and(|a| now - a.0 > 5.) {
            self.attacks.pop_front();
        }
        if level < 0.0001 {
            self.silent += now - before;
            if self.silent >= 1.25 {
                self.reset();
                return false;
            }
        } else {
            self.silent = 0.;
        }

        let mut estimate = None;
        self.meter.process(pcm, |update| {
            let period = update.meter.periods.beat;
            if update.beatyness > 0. && (0.25..=1.2).contains(&period) {
                estimate = Some((update.meter.beat_time, period));
            }
        });
        if let Some((phase, period)) = estimate {
            let anchor = phase - self.meter.resampler_delay() as f64 / 44100.;
            self.grid = Some(if now >= 2.5 {
                self.adjust(anchor, period)
            } else {
                (anchor, period)
            });
        }
        let due = if let Some((phase, period)) = self.grid {
            let distance = (now - phase).rem_euclid(period);
            let close = distance < 0.065 || period - distance < 0.055;
            (attack && close) || distance <= now - before
        } else {
            attack
        };
        if due && now - self.last > 0.19 && self.silent == 0. {
            self.last = now;
            return true;
        }
        false
    }
}

pub(crate) fn attack_gain(delta: f32, noise: f32) -> f32 {
    if delta <= (noise * 3.0).max(0.0005) {
        0.0
    } else {
        ((delta / (noise * 3.0).max(0.0005)).ln_1p() / 2.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_discards_old_track() {
        let mut d = BeatDetector::new(44100);
        for n in 0..400 {
            d.push(&[if n % 50 == 0 { 0.2 } else { 0. }; 441]);
        }
        d.reset();
        for _ in 0..200 {
            assert!(!d.push(&[0.; 441]));
        }
        assert!(d.push(&[0.2; 441]));
    }
}

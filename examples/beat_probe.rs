//! Измеряемый прототип ритма. Запускать с --release.

#[cfg(windows)]
#[path = "../src/beat.rs"]
mod beat;
#[cfg(windows)]
#[path = "../src/beat_capture.rs"]
mod beat_capture;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    probe::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Прототип WASAPI запускается в Windows");
}

#[cfg(windows)]
mod probe {
    use super::{
        beat::BeatDetector,
        beat_capture::{capture, SAMPLE_RATE},
    };
    use rodio::{buffer::SamplesBuffer, Decoder, OutputStream, Sink, Source};
    use std::{
        f64::consts::TAU,
        fs::File,
        io::BufReader,
        time::{Duration, Instant},
    };

    const RATE: f64 = SAMPLE_RATE as f64;
    const TOLERANCE: f64 = 0.070;
    const INTRO: f64 = 0.35;
    const WARMUP: Duration = Duration::from_secs(15);

    struct Probe {
        detector: BeatDetector,
        rate: u32,
        samples: usize,
        pulses: Vec<f64>,
        first_audio: Option<f64>,
    }

    impl Probe {
        fn new(rate: u32) -> Result<Self, Box<dyn std::error::Error>> {
            Ok(Self {
                detector: BeatDetector::new(rate),
                rate,
                samples: 0,
                pulses: Vec::new(),
                first_audio: None,
            })
        }

        fn push(&mut self, pcm: &[f32]) {
            let block_size = (self.rate as usize / 100).max(1);
            let mut consumed = 0;
            for block in pcm.chunks(block_size) {
                consumed += block.len();
                let now_samples = self.samples + consumed;
                let now = now_samples as f64 / f64::from(self.rate);
                if let Some(first) = block.iter().position(|sample| sample.abs() >= 0.012) {
                    self.first_audio.get_or_insert(
                        (self.samples + consumed - block.len() + first) as f64
                            / f64::from(self.rate),
                    );
                }
                if self.detector.push(block) {
                    self.pulses.push(now);
                }
            }
            self.samples += pcm.len();
        }

        #[cfg(test)]
        fn reset_segment(&mut self) {
            self.detector.reset();
            self.first_audio = None;
        }
    }

    // Маркеры четвертей известны заранее. В музыкальном режиме добавляем
    // восьмые, бочку, рабочий барабан и устойчивый бас между ударами.
    fn fixture(bpm: u32, seconds: u32, music: bool) -> (Vec<f32>, Vec<f64>) {
        let period = 60.0 / f64::from(bpm);
        let samples = (0..SAMPLE_RATE * seconds)
            .map(|i| {
                let t = f64::from(i) / RATE - INTRO;
                if t < 0.0 {
                    return 0.0;
                }
                let quarter = t / period;
                let age = t % period;
                let click = 0.12 * (-age * 175.0).exp() * (TAU * 1300.0 * age).cos();
                if !music {
                    return click as f32;
                }
                let noise = f64::from(i.wrapping_mul(1664525).wrapping_add(1013904223) >> 16)
                    / 32768.0
                    - 1.0;
                let hat = noise * 0.025 * (-(t % (period / 2.0)) * 220.0).exp();
                let drum = if quarter as u32 % 2 == 0 {
                    0.11 * (-age * 28.0).exp() * (TAU * 58.0 * age).sin()
                } else {
                    0.08 * (-age * 39.0).exp() * noise
                };
                let bass = 0.025 * (TAU * 109.0 * t).sin() * (-(t % (2.0 * period)) * 2.0).exp();
                (click + drum + hat + bass) as f32
            })
            .collect();
        let beats = (0..)
            .map(|i| INTRO + f64::from(i) * period)
            .take_while(|t| *t < f64::from(seconds))
            .collect();
        (samples, beats)
    }

    #[derive(Debug, PartialEq)]
    struct Score {
        hits: usize,
        false_positives: usize,
        false_negatives: usize,
        p95_ms: Option<f64>,
    }

    fn score(pulses: &[f64], reference: &[f64], from: f64, to: f64) -> Score {
        let mut matched = vec![false; pulses.len()];
        let mut hits = 0;
        let mut errors = Vec::new();
        let (mut p, mut r) = (0, 0);
        while p < pulses.len() && r < reference.len() {
            if (pulses[p] - reference[r]).abs() <= TOLERANCE {
                matched[p] = true;
                if (from..to).contains(&reference[r]) {
                    hits += 1;
                    errors.push((pulses[p] - reference[r]).abs() * 1000.0);
                }
                p += 1;
                r += 1;
            } else if pulses[p] < reference[r] {
                p += 1;
            } else {
                r += 1;
            }
        }
        let expected = reference.iter().filter(|t| (from..to).contains(t)).count();
        let false_positives = pulses
            .iter()
            .enumerate()
            .filter(|(i, t)| (from..to).contains(t) && !matched[*i])
            .count();
        errors.sort_unstable_by(f64::total_cmp);
        let p95_ms = (!errors.is_empty()).then(|| errors[(errors.len() * 95).div_ceil(100) - 1]);
        Score {
            hits,
            false_positives,
            false_negatives: expected - hits,
            p95_ms,
        }
    }

    fn print_score(pulses: &[f64], reference: &[f64], from: f64, to: f64) {
        let s = score(pulses, reference, from, to);
        let shown = s.hits + s.false_positives;
        let expected = s.hits + s.false_negatives;
        let f1 = 2.0 * s.hits as f64 / (shown + expected).max(1) as f64;
        let p95 = s
            .p95_ms
            .map_or_else(|| "n/a".to_owned(), |v| format!("{v:.1}"));
        println!("{from:5.1}..{to:5.1}s hits={} fp={} fn={} pulses={shown} F1={f1:.3} phase_p95_ms={p95}", s.hits, s.false_positives, s.false_negatives);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn score_pairs_once_and_attributes_boundary_by_reference_and_pulse() {
            let s = score(&[1.02, 2.01], &[1.0, 2.0], 0.0, 3.0);
            assert_eq!(s.hits, 2);
            assert_eq!(s.false_positives, 0);
            assert_eq!(s.false_negatives, 0);
            assert_eq!(score(&[1.0, 1.01], &[1.0], 0.0, 3.0).false_positives, 1);
            assert_eq!(score(&[1.071], &[1.0], 0.0, 3.0).hits, 0);
            let boundary = score(&[15.02], &[14.98], 15.0, 20.0);
            assert_eq!(boundary.hits, 0);
            assert_eq!(boundary.false_positives, 0);
        }

        #[test]
        fn score_handles_empty_inputs_and_missing_p95() {
            let a = score(&[], &[1.0], 0.0, 2.0);
            assert_eq!((a.hits, a.false_positives, a.false_negatives), (0, 0, 1));
            assert_eq!(a.p95_ms, None);
            let b = score(&[1.0], &[], 0.0, 2.0);
            assert_eq!((b.hits, b.false_positives, b.false_negatives), (0, 1, 0));
            assert_eq!(score(&[], &[], 0.0, 2.0).p95_ms, None);
        }

        #[test]
        fn reset_after_pause_matches_fresh_tracker_and_uses_global_probe_time() {
            let (first, _) = fixture(120, 8, true);
            let (second, _) = fixture(80, 8, true);
            let mut probe = Probe::new(SAMPLE_RATE).unwrap();
            probe.push(&first);
            let old_pulses = probe.pulses.len();
            assert!(old_pulses > 0);
            probe.reset_segment();
            probe.push(&vec![0.0; SAMPLE_RATE as usize * 2]);
            assert_eq!(probe.pulses.len(), old_pulses);
            probe.reset_segment();
            let segment_start = probe.samples;
            probe.push(&second);

            let mut fresh = BeatDetector::new(SAMPLE_RATE);
            let block = (SAMPLE_RATE as usize / 100).max(1);
            let mut relative = Vec::new();
            let mut consumed = 0;
            for pcm in second.chunks(block) {
                consumed += pcm.len();
                if fresh.push(pcm) {
                    relative.push(consumed as f64 / f64::from(SAMPLE_RATE));
                }
            }
            let actual: Vec<_> = probe.pulses[old_pulses..]
                .iter()
                .map(|t| t - segment_start as f64 / f64::from(SAMPLE_RATE))
                .collect();
            assert_eq!(actual.len(), relative.len());
            assert!(actual
                .iter()
                .zip(&relative)
                .all(|(a, b)| (a - b).abs() < 0.001));
            assert!(probe.pulses[..old_pulses]
                .iter()
                .all(|t| *t < segment_start as f64 / f64::from(SAMPLE_RATE)));
        }

        #[test]
        fn half_and_double_tempo_clicks_keep_the_beat() {
            for bpm in [60, 120, 160, 180] {
                let (pcm, beats) = fixture(bpm, 14, false);
                let mut probe = Probe::new(SAMPLE_RATE).unwrap();
                probe.push(&pcm);
                let result = score(&probe.pulses, &beats, 7.0, 14.0);
                assert!(
                    result.hits > 0 && result.false_positives + result.false_negatives <= 1,
                    "{bpm} BPM: {result:?}"
                );
            }
        }
    }

    fn cpu_seconds() -> Result<f64, Box<dyn std::error::Error>> {
        use windows::Win32::{
            Foundation::FILETIME,
            System::Threading::{GetCurrentProcess, GetProcessTimes},
        };
        let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
        unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )?
        };
        let ticks =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        Ok((ticks(kernel) + ticks(user)) as f64 * 1e-7)
    }

    fn offline(pcm: &[f32], beats: &[f64], rate: u32) -> Result<(), Box<dyn std::error::Error>> {
        let mut probe = Probe::new(rate)?;
        let start = Instant::now();
        probe.push(pcm);
        let length = pcm.len() as f64 / f64::from(rate);
        let first = probe.pulses.first().copied().unwrap_or(f64::NAN);
        println!(
            "first_pulse_s={first:.2} analysis_ms_per_audio_s={:.2}",
            start.elapsed().as_secs_f64() * 1000.0 / length
        );
        print_score(&probe.pulses, beats, 0.0, length);
        if length > 15.0 {
            print_score(&probe.pulses, beats, 15.0, length);
        }
        Ok(())
    }

    fn live(mode: &str, seconds: u32, bpm: u32) -> Result<(), Box<dyn std::error::Error>> {
        let (pcm, beats) = fixture(bpm, seconds + WARMUP.as_secs() as u32 + 3, true);
        let (_stream, output) = OutputStream::try_default()?;
        let sink = Sink::try_new(&output)?;
        sink.pause();
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, pcm));
        let mut probe = Probe::new(SAMPLE_RATE)?;
        let duration = WARMUP + Duration::from_secs(u64::from(seconds));
        let mut frames = 0;
        let mut peak = 0.0_f32;
        let mut measurement = None;
        match mode {
            "baseline" => {
                sink.play();
                std::thread::sleep(WARMUP);
                measurement = Some((Instant::now(), cpu_seconds()?));
                std::thread::sleep(duration - WARMUP);
            }
            "capture" | "analysis" => std::thread::scope(|scope| {
                // CPAL уже настроил COM на потоке воспроизведения.
                scope
                    .spawn(|| {
                        let start = std::cell::OnceCell::new();
                        capture(
                            std::process::id(),
                            duration,
                            || {
                                sink.play();
                                start.get_or_init(Instant::now);
                            },
                            |samples| {
                                if measurement.is_none()
                                    && start.get().is_some_and(|t| t.elapsed() >= WARMUP)
                                {
                                    if let Ok(cpu) = cpu_seconds() {
                                        measurement = Some((Instant::now(), cpu));
                                    }
                                }
                                frames += samples.len();
                                for sample in samples {
                                    peak = peak.max(sample.abs());
                                }
                                if mode == "analysis" {
                                    probe.push(samples);
                                }
                            },
                        )
                    })
                    .join()
                    .map_err(|_| "Поток WASAPI завершился с ошибкой")?
            })?,
            _ => return Err("режим должен быть baseline, capture или analysis".into()),
        }
        let (measured_at, before) =
            measurement.ok_or("Не удалось начать замер CPU после прогрева")?;
        let wall = measured_at.elapsed().as_secs_f64();
        let cpu = cpu_seconds()? - before;
        sink.stop();
        let length = frames as f64 / RATE;
        if mode != "baseline" && (length - duration.as_secs_f64()).abs() > 0.125 {
            return Err(format!(
                "Неполный PCM: {length:.3} с из {:.3} с",
                duration.as_secs_f64()
            )
            .into());
        }
        println!(
            "live={mode}  s={wall:.2}  one_cpu_pct={:.2}  pcm_frames={frames}  peak={peak:.3}",
            100.0 * cpu / wall
        );
        if mode == "analysis" {
            let first = probe
                .first_audio
                .ok_or("В захваченном аудио нет контрольного сигнала")?;
            if !(0.1..=0.6).contains(&first) {
                return Err("Потерян старт контрольного сигнала".into());
            }
            let reference: Vec<_> = beats.iter().map(|t| t + first - INTRO).collect();
            print_score(&probe.pulses, &reference, 0.0, length);
            if length > 15.0 {
                print_score(&probe.pulses, &reference, 15.0, length);
            }
        }
        Ok(())
    }

    // Контрольный алгоритм: положительные изменения спектра без предсказания сетки.
    fn spectral_attacks(pcm: &[f32], rate: u32) -> Vec<f64> {
        use rustfft::{num_complex::Complex32, FftPlanner};
        let size = (rate as usize / 50).next_power_of_two();
        let hop = rate as usize / 100;
        let fft = FftPlanner::new().plan_fft_forward(size);
        let mut scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        let mut window = vec![Complex32::default(); size];
        let mut old = vec![0.0; size / 2];
        let hann: Vec<_> = (0..size)
            .map(|i| (0.5 - 0.5 * (TAU * i as f64 / size as f64).cos()) as f32)
            .collect();
        let mut average = 0.0;
        let mut attacks = Vec::new();
        for (frame, input) in pcm.windows(size).step_by(hop).enumerate() {
            for ((out, sample), weight) in window.iter_mut().zip(input).zip(&hann) {
                *out = Complex32::new(sample * weight, 0.0);
            }
            fft.process_with_scratch(&mut window, &mut scratch);
            let mut flux = 0.0;
            for (bin, last) in window.iter().zip(&mut old) {
                let power = bin.norm();
                flux += (power - *last).max(0.0);
                *last = power;
            }
            average += 0.04 * (flux - average);
            let t = (frame * hop + size) as f64 / f64::from(rate);
            if flux > (average * 2.2).max(0.01) && attacks.last().is_none_or(|last| t - last > 0.19)
            {
                attacks.push(t);
            }
        }
        attacks
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let args: Vec<_> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("wav") if args.len() == 3 => {
                let source = Decoder::new(BufReader::new(File::open(&args[1])?))?;
                let channels = source.channels() as usize;
                let rate = source.sample_rate();
                if channels == 0 || !(8000..=192000).contains(&rate) {
                    return Err("Нужен WAV с частотой от 8 до 192 кГц".into());
                }
                let interleaved: Vec<f32> = source.convert_samples().collect();
                let pcm: Vec<_> = interleaved
                    .chunks_exact(channels)
                    .map(|frame| frame.iter().sum::<f32>() / channels as f32)
                    .collect();
                let beats = std::fs::read_to_string(&args[2])?
                    .lines()
                    .filter_map(|line| line.split_whitespace().next())
                    .map(str::parse)
                    .collect::<Result<Vec<f64>, _>>()?;
                if beats.is_empty()
                    || beats.iter().any(|t| !t.is_finite() || *t < 0.0)
                    || beats.windows(2).any(|w| w[0] >= w[1])
                {
                    return Err("Ожидаются возрастающие отметки долей в секундах".into());
                }
                let start = Instant::now();
                let attacks = spectral_attacks(&pcm, rate);
                let duration = pcm.len() as f64 / f64::from(rate);
                println!(
                    "RustFFT ms/s={:.2}",
                    start.elapsed().as_secs_f64() * 1000.0 / duration
                );
                print_score(&attacks, &beats, 0.0, duration);
                println!("Timer Pro");
                offline(&pcm, &beats, rate)
            }
            Some("live") if args.len() == 4 => {
                let (seconds, bpm) = (args[2].parse()?, args[3].parse()?);
                if !(5..=180).contains(&seconds) || !(60..=180).contains(&bpm) {
                    return Err("Допустимы 5–180 секунд и 60–180 BPM".into());
                }
                live(&args[1], seconds, bpm)
            }
            None => {
                for bpm in [60, 80, 120, 160, 180] {
                    for music in [false, true] {
                        println!(
                            "{bpm} BPM, {}",
                            if music { "drums and bass" } else { "click" }
                        );
                        let (pcm, beats) = fixture(bpm, 30, music);
                        offline(&pcm, &beats, SAMPLE_RATE)?;
                    }
                }
                let mut silence = Probe::new(SAMPLE_RATE)?;
                silence.push(&vec![0.0; SAMPLE_RATE as usize * 5]);
                assert!(silence.pulses.is_empty());
                println!("silence: zero pulses");
                Ok(())
            }
            _ => Err("beat_probe [wav FILE BEATS | live MODE SECONDS BPM]".into()),
        }
    }
}

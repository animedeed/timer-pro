//! Захват PCM процесса через Windows Application Loopback.

use std::time::Duration;

pub const SAMPLE_RATE: u32 = 44_100;

pub fn capture_until(
    pid: u32,
    duration: Duration,
    started_playback: impl FnOnce(),
    mut cancelled: impl FnMut() -> bool,
    mut on_samples: impl FnMut(&[f32]),
) -> Result<(), String> {
    use std::time::Instant;
    use wasapi::{
        AudioClient, Direction, SampleType, StreamMode, WasapiError, WaveFormat, deinitialize,
        initialize_mta,
    };

    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: создаётся только после успешного initialize_mta и
            // уничтожается после всех COM-объектов WASAPI в capture.
            unsafe { deinitialize() };
        }
    }

    fn wasapi_error(context: &str, error: impl std::fmt::Display) -> String {
        format!("{context}: {error}")
    }

    if cancelled() {
        return Ok(());
    }
    initialize_mta()
        .ok()
        .map_err(|error| wasapi_error("COM MTA init", error))?;
    let _com = ComGuard;

    // Application Loopback возвращает стерео PCM16 с частотой дискретизации
    // 44,1 кГц; engine выполняет конвертацию при необходимости.
    let format = WaveFormat::new(16, 16, SampleType::Int, SAMPLE_RATE as usize, 2, None);
    let mut client = AudioClient::new_application_loopback_client(pid, true)
        .map_err(|error| wasapi_error("создание process loopback", error))?;
    client
        .initialize_client(
            &format,
            Direction::Capture,
            StreamMode::EventsShared {
                autoconvert: true,
                buffer_duration_hns: 0,
            },
            None,
        )
        .map_err(|error| wasapi_error("инициализация WASAPI", error))?;

    let event = client
        .set_get_eventhandle()
        .map_err(|error| wasapi_error("создание event handle", error))?;
    let capture = client
        .get_audiocaptureclient()
        .map_err(|error| wasapi_error("получение capture client", error))?;

    // Размер пакета узнаём из очереди WASAPI: GetBufferSize для process
    // loopback может сообщать чрезмерное значение.
    let mut bytes = Vec::<u8>::new();
    let mut mono = Vec::<f32>::new();
    if cancelled() {
        return Ok(());
    }
    client
        .start_stream()
        .map_err(|error| wasapi_error("запуск WASAPI", error))?;
    started_playback();
    let started = Instant::now();
    let mut have_packet = false;

    let result = (|| {
        'capture: while started.elapsed() < duration && !cancelled() {
            // Короткое ожидание ограничивает остановку и не блокирует её
            // дольше 50 мс при отсутствии звука/сигнала события.
            match event.wait_for_event(50) {
                Ok(()) | Err(WasapiError::EventTimeout) => {}
                Err(error) => return Err(wasapi_error("ожидание аудиопакета", error)),
            }

            // Не более 16 пакетов за один заход: очередь не может удерживать
            // поток бесконечно, а перед каждым чтением размер буфера уже
            // соответствует размеру следующего пакета.
            for _ in 0..16 {
                if started.elapsed() >= duration || cancelled() {
                    break 'capture;
                }
                let frames_hint = capture
                    .get_next_packet_size()
                    .map_err(|error| wasapi_error("размер аудиопакета", error))?
                    .unwrap_or(0) as usize;
                if frames_hint == 0 {
                    break;
                }

                let required = frames_hint
                    .checked_mul(4)
                    .ok_or_else(|| "слишком большой аудиопакет".to_owned())?;
                if bytes.len() < required {
                    bytes.resize(required, 0);
                }
                let (frames, info) = capture
                    .read_from_device(&mut bytes)
                    .map_err(|error| wasapi_error("чтение аудиопакета", error))?;
                if frames == 0 {
                    continue;
                }
                if have_packet && info.flags.data_discontinuity {
                    // Сохраняем сессию захвата, но явно разрываем временную
                    // историю детектора. Пустой срез служит маркером разрыва.
                    on_samples(&[]);
                }
                have_packet = true;
                let sample_count = frames as usize * 2;
                mono.clear();
                mono.reserve(frames as usize);
                for frame in bytes[..sample_count * 2].chunks_exact(4) {
                    let left = i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0;
                    let right = i16::from_le_bytes([frame[2], frame[3]]) as f32 / 32768.0;
                    mono.push((left + right) * 0.5);
                }
                if started.elapsed() < duration {
                    on_samples(&mono);
                }
            }
        }
        Ok(())
    })();

    let stop_result = client
        .stop_stream()
        .map_err(|error| wasapi_error("остановка WASAPI", error));
    result.and(stop_result)
}

#[allow(dead_code)]
pub fn capture(
    pid: u32,
    duration: Duration,
    started_playback: impl FnOnce(),
    on_samples: impl FnMut(&[f32]),
) -> Result<(), String> {
    capture_until(pid, duration, started_playback, || false, on_samples)
}

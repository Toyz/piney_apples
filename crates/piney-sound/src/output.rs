//! Playing the mixer through the default output device with cpal: rendered
//! ahead on a thread of its own ([`crate::ahead`]), the device's callback
//! laying what is ready out for its channels. With no device (CI, no sound
//! server) there is no stream and nothing fails: the game goes on in silence.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::ahead::{BLOCK, Mixing};
use crate::mixer::lock;
use crate::{AudioBackend, Mixer, RATE};

pub struct Output {
    // The callback ends before the thread that feeds it.
    _stream: cpal::Stream,
    _mixing: Mixing,
    pub rate: u32,
    pub channels: u16,
}

/// Linear resampling of the mixer's 48 kHz stereo to `rate`.
struct Resampler {
    rate: u32,
    /// Position between `prev` and `next` in 1/rate steps of 48 kHz time.
    phase: u64,
    prev: [i16; 2],
    next: [i16; 2],
}

impl Resampler {
    fn new(rate: u32) -> Resampler {
        Resampler { rate, phase: 0, prev: [0; 2], next: [0; 2] }
    }

    fn fill<B: AudioBackend>(&mut self, mixer: &mut Mixer<B>, out: &mut [[f32; 2]]) {
        if self.rate == RATE {
            let mut samples = [0i16; 2 * BLOCK];
            let samples = &mut samples[..2 * out.len()];
            mixer.render(samples);
            for (frame, s) in out.iter_mut().zip(samples.as_chunks::<2>().0) {
                *frame = s.map(|s| f32::from(s) / 32768.0);
            }
            return;
        }
        for frame in out {
            // phase counts in units of 1/(rate) of an input sample.
            while self.phase >= u64::from(self.rate) {
                self.phase -= u64::from(self.rate);
                self.prev = self.next;
                mixer.render(&mut self.next);
            }
            let t = self.phase as f32 / self.rate as f32;
            *frame = std::array::from_fn(|side| {
                let [a, b] = [self.prev, self.next].map(|s| f32::from(s[side]));
                (a + (b - a) * t) / 32768.0
            });
            self.phase += u64::from(RATE);
        }
    }
}

/// Why nothing can be heard.
#[derive(Debug)]
pub enum OutputError {
    NoDevice,
    /// The device takes samples in a form the port does not make.
    Format(SampleFormat),
    Device(cpal::Error),
    /// No thread to mix on.
    Thread(std::io::Error),
}

impl std::fmt::Display for OutputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputError::NoDevice => write!(f, "no output device"),
            OutputError::Format(s) => write!(f, "unsupported sample format {s}"),
            OutputError::Device(e) => write!(f, "{e}"),
            OutputError::Thread(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for OutputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OutputError::Device(e) => Some(e),
            OutputError::Thread(e) => Some(e),
            OutputError::NoDevice | OutputError::Format(_) => None,
        }
    }
}

fn build<T, B>(
    device: &cpal::Device,
    config: StreamConfig,
    mixer: Arc<Mutex<Mixer<B>>>,
) -> Result<(cpal::Stream, Mixing), OutputError>
where
    T: SizedSample + FromSample<f32>,
    B: AudioBackend,
{
    let channels = config.channels as usize;
    let mut resampler = Resampler::new(config.sample_rate);
    let render = move |block: &mut [[f32; 2]]| resampler.fill(&mut lock(&mixer), block);
    let (mixing, mut ready) = Mixing::start(config.sample_rate, render).map_err(OutputError::Thread)?;
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                data.fill(T::from_sample(0.0f32));
                ready.take(data.len() / channels.max(1), |i, [l, r]| {
                    let frame = &mut data[i * channels..(i + 1) * channels];
                    match channels {
                        1 => frame[0] = T::from_sample((l + r) * 0.5),
                        _ => {
                            frame[0] = T::from_sample(l);
                            frame[1] = T::from_sample(r);
                        }
                    }
                });
            },
            |e| tracing::warn!("{e}"),
            None,
        )
        .map_err(OutputError::Device)?;
    stream.play().map_err(OutputError::Device)?;
    Ok((stream, mixing))
}

impl Output {
    /// The default device, preferring 48 kHz when it offers it. `Err` when
    /// there is no device or it will not open; the caller carries on silent.
    pub fn open<B: AudioBackend>(mixer: Arc<Mutex<Mixer<B>>>) -> Result<Output, OutputError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(OutputError::NoDevice)?;
        let default = device.default_output_config().map_err(OutputError::Device)?;
        let mut chosen = default;
        if default.sample_rate() != RATE
            && let Ok(configs) = device.supported_output_configs()
        {
            for c in configs {
                if c.channels() >= 2
                    && c.sample_format() == default.sample_format()
                    && c.min_sample_rate() <= RATE
                    && RATE <= c.max_sample_rate()
                {
                    chosen = c.with_sample_rate(RATE);
                    break;
                }
            }
        }
        let format = chosen.sample_format();
        let config: StreamConfig = chosen.into();
        let (rate, channels) = (config.sample_rate, config.channels);
        let (stream, mixing) = match format {
            SampleFormat::F32 => build::<f32, B>(&device, config, mixer),
            SampleFormat::I16 => build::<i16, B>(&device, config, mixer),
            SampleFormat::I32 => build::<i32, B>(&device, config, mixer),
            SampleFormat::U16 => build::<u16, B>(&device, config, mixer),
            SampleFormat::F64 => build::<f64, B>(&device, config, mixer),
            other => Err(OutputError::Format(other)),
        }?;
        tracing::debug!("sound at {rate} Hz, {channels} channels, {:?} frames at a time", stream.buffer_size().ok());
        Ok(Output { _stream: stream, _mixing: mixing, rate, channels })
    }
}

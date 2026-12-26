//! Playing the mixer through the default output device with cpal: rendered
//! ahead on a thread of its own ([`crate::ahead`]), the device's callback
//! laying what is ready out for its channels. With no device (CI, no sound
//! server) there is no stream and nothing fails: the game goes on in silence.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::ahead::{BLOCK, Mixing};
use crate::mixer::lock;
use crate::sinc::{Kernel, TAPS};
use crate::{AudioBackend, Mixer, RATE};

pub struct Output {
    // The callback ends before the thread that feeds it.
    _stream: cpal::Stream,
    _mixing: Mixing,
    pub rate: u32,
    pub channels: u16,
}

/// The mixer's 48 kHz stereo at the device's own rate.
struct Resampler {
    rate: u32,
    /// How far past the middle of `past` the next frame is, in 1/`rate` of a
    /// sample.
    phase: u64,
    /// Each side's last samples.
    past: [[f32; TAPS]; 2],
    kernel: Kernel,
}

impl Resampler {
    fn new(rate: u32) -> Resampler {
        let kernel = Kernel::new(f64::from(RATE) / f64::from(rate));
        Resampler { rate, phase: 0, past: [[0.0; TAPS]; 2], kernel }
    }

    /// `out` filled with what `render` makes, at most [`BLOCK`] frames.
    fn fill(&mut self, mut render: impl FnMut(&mut [i16]), out: &mut [[f32; 2]]) {
        let float = |s: i16| f32::from(s) / 32768.0;
        if self.rate == RATE {
            let mut samples = [0i16; 2 * BLOCK];
            let samples = &mut samples[..2 * out.len()];
            render(samples);
            for (frame, s) in out.iter_mut().zip(samples.as_chunks::<2>().0) {
                *frame = s.map(float);
            }
            return;
        }
        let rate = u64::from(self.rate);
        for frame in out {
            while self.phase >= rate {
                self.phase -= rate;
                let mut next = [0i16; 2];
                render(&mut next);
                for (past, s) in self.past.iter_mut().zip(next) {
                    past.copy_within(1.., 0);
                    past[TAPS - 1] = float(s);
                }
            }
            let part = self.phase as f32 / rate as f32;
            *frame = self.past.each_ref().map(|past| self.kernel.at(past, part));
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
    let render = move |block: &mut [[f32; 2]]| {
        let mut mixer = lock(&mixer);
        resampler.fill(|samples| mixer.render(samples), block);
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone at the rates devices have is that tone, half a kernel later.
    #[test]
    fn a_tone_at_the_devices_rate() {
        let tone = |seconds: f64| (seconds * 3000.0 * std::f64::consts::TAU).sin() * 0.5;
        for rate in [44_100, 88_200, 96_000, 192_000] {
            let mut resampler = Resampler::new(rate);
            let mut n = 0;
            let mut out = Vec::new();
            for _ in 0..100 {
                let mut block = [[0.0; 2]; BLOCK];
                let render = |samples: &mut [i16]| {
                    for frame in samples.as_chunks_mut::<2>().0 {
                        let s = (tone(f64::from(n) / f64::from(RATE)) * 32768.0).round() as i16;
                        *frame = [s, -s];
                        n += 1;
                    }
                };
                resampler.fill(render, &mut block);
                out.extend(block);
            }
            // The first frame out is as far before the first sample as the
            // kernel's newer half is long, and one more: none was read yet.
            let late = (TAPS / 2 + 1) as f64 / f64::from(RATE);
            let wrong = out.iter().enumerate().skip(200).map(|(n, [l, r])| {
                assert_eq!(*l, -*r);
                (f64::from(*l) - tone(n as f64 / f64::from(rate) - late)).abs()
            });
            let most = wrong.fold(0.0, f64::max);
            assert!(most < 0.001, "{rate}: {most} off");
        }
    }
}

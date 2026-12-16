//! Sound output through cpal (WASAPI on Windows, ALSA on Linux, which reaches PipeWire and PulseAudio through their ALSA
//! plug-ins). The callback only asks the [`Transport`] to fill each buffer; all the playing logic lives, and is tested, there.
//! Opening a stream touches real hardware, so it is never done in tests or on the host Mac.
use crate::transport::Transport;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

pub struct Output {
    _stream: Stream,
    lost: Arc<AtomicBool>,
    pub device: String,
}

impl Output {
    /// Open the default output device and start pulling from `transport`. The stream runs (silent) until a song plays.
    pub fn start(transport: Arc<Transport>) -> Result<Output, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("No sound device was found. Plug in speakers or headphones and Tom will pick them up.")?;
        let name = device.description().map(|d| d.to_string()).unwrap_or_else(|_| "Default output".into());
        let config = device.default_output_config().map_err(|e| format!("The sound device would not say what it can play: {e}"))?;
        let format = config.sample_format();
        let cfg: StreamConfig = config.into();
        let lost = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &cfg, transport, lost.clone()),
            SampleFormat::I16 => build::<i16>(&device, &cfg, transport, lost.clone()),
            SampleFormat::U16 => build::<u16>(&device, &cfg, transport, lost.clone()),
            SampleFormat::I32 => build::<i32>(&device, &cfg, transport, lost.clone()),
            other => Err(format!("This sound device uses a sample format Tom does not play yet ({other}).")),
        }?;
        stream.play().map_err(|e| format!("The sound device would not start: {e}"))?;
        Ok(Output { _stream: stream, lost, device: name })
    }

    /// True once the device went away (headphones unplugged on some systems, a driver reset); the app opens a new stream.
    pub fn lost(&self) -> bool { self.lost.load(Relaxed) }
}

fn build<T: SizedSample + FromSample<f32> + Send + 'static>(device: &cpal::Device, cfg: &StreamConfig, transport: Arc<Transport>, lost: Arc<AtomicBool>) -> Result<Stream, String> {
    let (channels, rate) = (cfg.channels as usize, cfg.sample_rate as u32);
    let mut scratch: Vec<f32> = Vec::with_capacity(16_384);
    device.build_output_stream(
        cfg.clone(),
        move |data: &mut [T], _| {
            scratch.resize(data.len(), 0.0);
            transport.fill(&mut scratch, channels, rate);
            for (o, s) in data.iter_mut().zip(scratch.iter()) { *o = T::from_sample(*s); }
        },
        move |err: Error| { if !matches!(err.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) { lost.store(true, Relaxed); } },
        None,
    ).map_err(|e| format!("Couldn't open the sound device: {e}"))
}

#[allow(dead_code)]
fn _sample_is_silence<T: Sample + FromSample<f32>>() -> T { T::from_sample(0.0) }

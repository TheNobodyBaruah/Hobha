//! The sound device of this computer. Only this file knows `cpal`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::feed::Feed;
use crate::mixer::Mixer;
use crate::player::{Opened, Output};

/// The device that the user has chosen in their system.
pub struct UsualDevice;

struct Playing {
    /// It plays until it is dropped.
    _stream: Stream,
    lost: Arc<AtomicBool>,
}

impl Opened for Playing {
    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }
}

impl Output for UsualDevice {
    fn open(&mut self, mixer: Arc<Mutex<Mixer>>) -> Result<Box<dyn Opened>, String> {
        open(mixer).map_err(|error| error.to_string())
    }
}

fn open(mixer: Arc<Mutex<Mixer>>) -> Result<Box<dyn Opened>, Error> {
    let device = cpal::default_host().default_output_device();
    let device = device.ok_or(Error::from(ErrorKind::DeviceNotAvailable))?;
    // What the device uses anyway. `Feed` makes everything else fit, so no device is refused for its numbers.
    let usual = device.default_output_config()?;
    let lost = Arc::new(AtomicBool::new(false));
    let (config, feed) = (usual.config(), Feed::new(mixer, usual.sample_rate()));
    let stream = match usual.sample_format() {
        SampleFormat::F32 => start::<f32>(&device, config, feed, lost.clone()),
        SampleFormat::F64 => start::<f64>(&device, config, feed, lost.clone()),
        SampleFormat::I8 => start::<i8>(&device, config, feed, lost.clone()),
        SampleFormat::I16 => start::<i16>(&device, config, feed, lost.clone()),
        SampleFormat::I24 => start::<cpal::I24>(&device, config, feed, lost.clone()),
        SampleFormat::I32 => start::<i32>(&device, config, feed, lost.clone()),
        SampleFormat::U8 => start::<u8>(&device, config, feed, lost.clone()),
        SampleFormat::U16 => start::<u16>(&device, config, feed, lost.clone()),
        SampleFormat::U32 => start::<u32>(&device, config, feed, lost.clone()),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    }?;
    Ok(Box::new(Playing {
        _stream: stream,
        lost,
    }))
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut feed: Feed,
    lost: Arc<AtomicBool>,
) -> Result<Stream, Error> {
    let channels = usize::from(config.channels);
    let stream = device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| feed.fill(out, channels),
        move |error| match error.kind() {
            // It goes on by itself after these.
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            // Such as headphones that were unplugged. The player opens the device that is the usual one then.
            _ => lost.store(true, Ordering::Relaxed),
        },
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

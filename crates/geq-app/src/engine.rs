//! Real-time playback with up to [`SLOTS`] EQ slots running in parallel, so switching
//! between them happens at the same playback position with every filter already settled.
//!
//! Switching is a short dip, not a crossfade: the old version fades out, the new one
//! fades in (raised-cosine, about 40 ms in all, per ITU-R BS.1116-3 § 4.2 Note 1; BS.1534
//! also rules out crossfades). A crossfade would let the tonal change itself be heard
//! during the transition and become a cue.
//!
//! The UI thread sends commands over a bounded channel; the audio callback never
//! blocks and returns replaced buffers to the UI thread to be freed there.

use crate::decode::Track;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use geq_core::dsp::Chain;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

/// Every chain gets this much headroom so boosts don't clip. Loudness matching is
/// relative to the flat chain, which also carries it.
pub const HEADROOM_DB: f64 = -8.0;
/// Number of EQ slots (A, B, and for ranking trials C and D).
pub const SLOTS: usize = 4;
/// Fade-out, and again fade-in, when switching slots.
const SWITCH_FADE_S: f32 = 0.02;
const DIP_S: f32 = 0.008;

enum Cmd {
    Track(Arc<Track>),
    Play(bool),
    Seek(usize),
    Loop(Option<(usize, usize)>),
    /// Replace all slots (with a short dip so the swap can't click) and select one.
    Slots(Box<[Chain; SLOTS]>, usize),
    Select(usize),
    Volume(f32),
}

enum Garbage {
    #[allow(dead_code)]
    Track(Arc<Track>),
    #[allow(dead_code)]
    Slots(Box<[Chain; SLOTS]>),
}

#[derive(Default)]
struct Shared {
    position: AtomicUsize,
    playing: AtomicBool,
    clipped: AtomicBool,
}

pub struct Engine {
    _stream: cpal::Stream,
    tx: SyncSender<Cmd>,
    garbage: Receiver<Garbage>,
    shared: Arc<Shared>,
    pub rate: u32,
    pub device_name: String,
    track: Option<Arc<Track>>,
}

impl Engine {
    pub fn start() -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow!("no audio output device"))?;
        let device_name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "default output".into());
        let config = device.default_output_config()?;
        let rate = config.sample_rate();
        let (tx, rx) = sync_channel(64);
        let (gtx, grx) = sync_channel(64);
        let shared = Arc::new(Shared::default());
        let renderer = Renderer::new(rate as f32, rx, gtx, shared.clone());
        use cpal::SampleFormat as F;
        let stream = match config.sample_format() {
            F::F32 => build::<f32>(&device, config.into(), renderer)?,
            F::F64 => build::<f64>(&device, config.into(), renderer)?,
            F::I16 => build::<i16>(&device, config.into(), renderer)?,
            F::I32 => build::<i32>(&device, config.into(), renderer)?,
            F::U16 => build::<u16>(&device, config.into(), renderer)?,
            f => return Err(anyhow!("unsupported output sample format {f}")),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            tx,
            garbage: grx,
            shared,
            rate,
            device_name,
            track: None,
        })
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.tx.try_send(cmd);
    }

    /// Free anything the audio thread handed back. Call regularly from the UI thread.
    pub fn collect_garbage(&self) {
        while self.garbage.try_recv().is_ok() {}
    }

    pub fn set_track(&mut self, track: Arc<Track>) {
        self.track = Some(track.clone());
        self.send(Cmd::Track(track));
    }

    pub fn track(&self) -> Option<&Arc<Track>> {
        self.track.as_ref()
    }

    pub fn play(&self, on: bool) {
        self.send(Cmd::Play(on));
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    pub fn seek_seconds(&self, s: f64) {
        self.send(Cmd::Seek((s.max(0.0) * self.rate as f64) as usize));
    }

    pub fn position_seconds(&self) -> f64 {
        self.shared.position.load(Ordering::Relaxed) as f64 / self.rate as f64
    }

    pub fn set_loop(&self, region: Option<(f64, f64)>) {
        let r = self.rate as f64;
        self.send(Cmd::Loop(region.map(|(a, b)| ((a * r) as usize, (b * r) as usize))));
    }

    /// Load up to [`SLOTS`] chains (unused slots play flat) and select one.
    pub fn set_slots(&mut self, chains: Vec<Chain>, select: usize) {
        let mut it = chains.into_iter();
        let slots: [Chain; SLOTS] = std::array::from_fn(|_| it.next().unwrap_or_else(|| Chain::flat(HEADROOM_DB)));
        self.send(Cmd::Slots(Box::new(slots), select));
    }

    pub fn select(&mut self, slot: usize) {
        self.send(Cmd::Select(slot));
    }

    pub fn set_volume(&self, v: f32) {
        self.send(Cmd::Volume(v));
    }

    /// True if the output clipped since the last call.
    pub fn take_clipped(&self) -> bool {
        self.shared.clipped.swap(false, Ordering::Relaxed)
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut r: Renderer,
) -> Result<cpal::Stream> {
    let channels = config.channels as usize;
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| r.render(data, channels),
        |e| eprintln!("audio stream error: {e}"),
        None,
    )?;
    Ok(stream)
}

struct Renderer {
    rx: Receiver<Cmd>,
    garbage: SyncSender<Garbage>,
    shared: Arc<Shared>,
    track: Option<Arc<Track>>,
    pos: usize,
    want_play: bool,
    loop_region: Option<(usize, usize)>,
    slots: Box<[Chain; SLOTS]>,
    /// Slot being heard, and the one asked for. They differ during a switch.
    current: usize,
    target: usize,
    /// Switch fade position: 1 = fully up, 0 = silent (the moment the slot changes).
    switch_phase: f32,
    fade_step: f32,
    /// Transport gain for play/pause/seek/slot-swap dips.
    tgain: f32,
    dip_step: f32,
    pending_seek: Option<usize>,
    pending_slots: Option<(Box<[Chain; SLOTS]>, usize)>,
    volume: f32,
}

impl Renderer {
    fn new(rate: f32, rx: Receiver<Cmd>, garbage: SyncSender<Garbage>, shared: Arc<Shared>) -> Self {
        Self {
            rx,
            garbage,
            shared,
            track: None,
            pos: 0,
            want_play: false,
            loop_region: None,
            slots: Box::new(std::array::from_fn(|_| Chain::flat(HEADROOM_DB))),
            current: 0,
            target: 0,
            switch_phase: 1.0,
            fade_step: 1.0 / (SWITCH_FADE_S * rate),
            tgain: 0.0,
            dip_step: 1.0 / (DIP_S * rate),
            pending_seek: None,
            pending_slots: None,
            volume: 1.0,
        }
    }

    fn handle_commands(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(Cmd::Track(t)) => {
                    if let Some(old) = self.track.replace(t) {
                        let _ = self.garbage.try_send(Garbage::Track(old));
                    }
                    self.pos = 0;
                    self.loop_region = None;
                    self.slots.iter_mut().for_each(Chain::reset);
                }
                Ok(Cmd::Play(p)) => self.want_play = p,
                Ok(Cmd::Seek(s)) => self.pending_seek = Some(s),
                Ok(Cmd::Loop(r)) => self.loop_region = r.filter(|(a, b)| b > a),
                Ok(Cmd::Slots(s, sel)) => {
                    if let Some((old, _)) = self.pending_slots.replace((s, sel)) {
                        let _ = self.garbage.try_send(Garbage::Slots(old));
                    }
                }
                Ok(Cmd::Select(s)) => self.target = s.min(SLOTS - 1),
                Ok(Cmd::Volume(v)) => self.volume = v,
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }

    fn render<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        self.handle_commands();
        let frames = self.track.as_ref().map_or(0, |t| t.frames());
        let dip_len = (1.0 / self.dip_step) as usize + 1;

        for frame in out.chunks_mut(channels.max(1)) {
            // Anything that would click (seek, slot swap, pause) waits for a short dip.
            let must_dip = self.pending_seek.is_some() || self.pending_slots.is_some();
            let tgt = if must_dip || !self.want_play || frames == 0 { 0.0 } else { 1.0 };
            if self.tgain < tgt {
                self.tgain = (self.tgain + self.dip_step).min(tgt);
            } else if self.tgain > tgt {
                self.tgain = (self.tgain - self.dip_step).max(tgt);
            }
            if self.tgain == 0.0 {
                if let Some(s) = self.pending_seek.take() {
                    self.pos = s.min(frames.saturating_sub(1));
                }
                if let Some((s, sel)) = self.pending_slots.take() {
                    let old = std::mem::replace(&mut self.slots, s);
                    let _ = self.garbage.try_send(Garbage::Slots(old));
                    self.target = sel.min(SLOTS - 1);
                    self.current = self.target;
                    self.switch_phase = 1.0;
                }
            }

            let playing = self.tgain > 0.0;
            let (l, r) = match (&self.track, playing) {
                (Some(t), true) if self.pos < frames => {
                    let (l, r) = (t.samples[2 * self.pos], t.samples[2 * self.pos + 1]);
                    self.pos += 1;
                    match self.loop_region {
                        Some((a, b)) if self.pos + dip_len >= b.min(frames) && self.pending_seek.is_none() => {
                            self.pending_seek = Some(a);
                        }
                        None if self.pos >= frames => {
                            self.pos = 0;
                            self.want_play = false;
                        }
                        _ => {}
                    }
                    (l, r)
                }
                _ => (0.0, 0.0),
            };

            // Switch: fade down, change slot at silence, fade up.
            if self.target != self.current {
                self.switch_phase = (self.switch_phase - self.fade_step).max(0.0);
                if self.switch_phase == 0.0 {
                    self.current = self.target;
                }
            } else {
                self.switch_phase = (self.switch_phase + self.fade_step).min(1.0);
            }
            let switch_gain = 0.5 - 0.5 * (std::f32::consts::PI * self.switch_phase).cos();
            // Every slot runs all the time, so its filters are settled when switched to.
            let (mut ol, mut or) = (0.0, 0.0);
            for (i, slot) in self.slots.iter_mut().enumerate() {
                let (sl, sr) = slot.process(l, r);
                if i == self.current {
                    (ol, or) = (sl, sr);
                }
            }
            let g = self.tgain * self.volume * switch_gain;
            ol *= g;
            or *= g;
            if ol.abs() > 1.0 || or.abs() > 1.0 {
                self.shared.clipped.store(true, Ordering::Relaxed);
                ol = ol.clamp(-1.0, 1.0);
                or = or.clamp(-1.0, 1.0);
            }

            match frame.len() {
                1 => frame[0] = T::from_sample((ol + or) * 0.5),
                _ => {
                    frame[0] = T::from_sample(ol);
                    frame[1] = T::from_sample(or);
                    for s in &mut frame[2..] {
                        *s = T::from_sample(0.0f32);
                    }
                }
            }
        }
        self.shared.position.store(self.pos, Ordering::Relaxed);
        self.shared.playing.store(self.want_play && frames > 0, Ordering::Relaxed);
    }
}

//! Motor sound. libfpv synthesises it from the motors' RPM (`fpv_audio_read`); we only feed a
//! waveOut device from a thread that runs while a drone flies. 4 buffers of 512 frames, so about
//! 46 ms is queued and the sound follows the throttle closely.

use crate::fpv::Api;
use crate::game::Grab;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Media::Audio::{
    CALLBACK_EVENT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const RATE: u32 = 44_100;
const CHANNELS: u32 = 2;
const FRAMES: usize = 512;
const BUFFERS: usize = 4;

static RUN: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Converts float samples to 16-bit, replacing NaN and clamping.
pub fn to_pcm(src: &[f32], dst: &mut [i16]) {
    for (d, &s) in dst.iter_mut().zip(src) {
        let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        *d = (v * 32767.0) as i16;
    }
}

/// A beep waiting to be mixed in: pitch in Hz, and how many samples are left of it.
static BEEP_HZ: AtomicU32 = AtomicU32::new(0);
static BEEP_LEFT: AtomicU32 = AtomicU32::new(0);

/// A short tone over the motors (race gates). Silent when the mod's sound is off.
pub fn beep(hz: u32, ms: u32) {
    BEEP_HZ.store(hz, Ordering::Relaxed);
    BEEP_LEFT.store(RATE * ms / 1000, Ordering::Relaxed);
}

/// The drone stands still (menu) or is gone (blown up): its motors must not hum on.
static MUTE: AtomicBool = AtomicBool::new(false);

pub fn mute(on: bool) {
    MUTE.store(on, Ordering::Relaxed);
}

/// Fades the motors out in about 10 ms when muted, and back in over 200 ms. `gain` carries on between buffers.
fn fade(mix: &mut [f32], gain: &mut f32, muted: bool) {
    let step = if muted { -1.0 / (0.01 * RATE as f32) } else { 1.0 / (0.2 * RATE as f32) };
    for s in mix.chunks_exact_mut(2) {
        *gain = (*gain + step).clamp(0.0, 1.0);
        s[0] *= *gain;
        s[1] *= *gain;
    }
}

/// Adds the waiting beep to stereo samples. `phase` carries on between buffers.
fn mix_beep(mix: &mut [f32], phase: &mut f32, volume: f32) {
    let left = BEEP_LEFT.load(Ordering::Relaxed);
    if left == 0 {
        *phase = 0.0;
        return;
    }
    let step = BEEP_HZ.load(Ordering::Relaxed) as f32 / RATE as f32 * std::f32::consts::TAU;
    let frames = (mix.len() / 2).min(left as usize);
    for (n, s) in mix.chunks_exact_mut(2).take(frames).enumerate() {
        let fade = ((left as usize - n) as f32 / 400.0).min(1.0);
        let v = phase.sin() * 0.22 * volume * fade;
        s[0] += v;
        s[1] += v;
        *phase = (*phase + step) % std::f32::consts::TAU;
    }
    // A beep started meanwhile is not cut short.
    let _ = BEEP_LEFT.compare_exchange(left, left - frames as u32, Ordering::Relaxed, Ordering::Relaxed);
}

/// Starts the sound thread. Does nothing if it already runs.
pub fn start(api: &'static Api, volume: f32) {
    let mut slot = THREAD.grab();
    if slot.is_some() {
        return;
    }
    unsafe {
        let _ = (api.fpv_audio_configure)(RATE, CHANNELS);
        (api.fpv_audio_set_volume)(volume.clamp(0.0, 1.0));
    }
    RUN.store(true, Ordering::Release);
    *slot = std::thread::Builder::new().name("fpvi-audio".into()).spawn(move || run(api)).ok();
    crate::log!("audio: {}", if slot.is_some() { "started" } else { "thread failed" });
}

/// Stops the thread and waits for it. Call before the drone is deleted.
pub fn stop() {
    RUN.store(false, Ordering::Release);
    if let Some(t) = THREAD.grab().take() {
        let _ = t.join();
        crate::log!("audio: stopped");
    }
}

pub fn set_volume(api: &Api, volume: f32) {
    unsafe { (api.fpv_audio_set_volume)(volume.clamp(0.0, 1.0)) };
}

fn run(api: &'static Api) {
    unsafe {
        let ev = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS as u16,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * CHANNELS * 2,
            nBlockAlign: (CHANNELS * 2) as u16,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut out = std::ptr::null_mut();
        let r = waveOutOpen(&mut out, WAVE_MAPPER, &fmt, ev as usize, 0, CALLBACK_EVENT);
        if r != 0 {
            crate::log!("audio: waveOutOpen failed ({r})");
            CloseHandle(ev);
            return;
        }
        let mut pcm = vec![[0i16; FRAMES * CHANNELS as usize]; BUFFERS];
        let mut hdr: Vec<WAVEHDR> = (0..BUFFERS).map(|_| std::mem::zeroed()).collect();
        for (h, buf) in hdr.iter_mut().zip(pcm.iter_mut()) {
            h.lpData = buf.as_mut_ptr().cast();
            h.dwBufferLength = std::mem::size_of_val(buf) as u32;
            waveOutPrepareHeader(out, h, std::mem::size_of::<WAVEHDR>() as u32);
            h.dwFlags |= WHDR_DONE; // free to fill
        }
        let mut mix = vec![0.0f32; FRAMES * CHANNELS as usize];
        let (mut phase, mut gain) = (0.0, 1.0);
        while RUN.load(Ordering::Acquire) {
            for (h, buf) in hdr.iter_mut().zip(pcm.iter_mut()) {
                if h.dwFlags & WHDR_DONE == 0 {
                    continue;
                }
                (api.fpv_audio_read)(mix.as_mut_ptr(), FRAMES as u32);
                fade(&mut mix, &mut gain, MUTE.load(Ordering::Relaxed));
                mix_beep(&mut mix, &mut phase, crate::settings::volume());
                to_pcm(&mix, buf);
                h.dwFlags &= !WHDR_DONE;
                waveOutWrite(out, h, std::mem::size_of::<WAVEHDR>() as u32);
            }
            WaitForSingleObject(ev, 50);
        }
        waveOutReset(out);
        for h in hdr.iter_mut() {
            waveOutUnprepareHeader(out, h, std::mem::size_of::<WAVEHDR>() as u32);
        }
        waveOutClose(out);
        CloseHandle(ev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beep_is_heard_and_ends() {
        beep(1000, 20); // 882 frames
        let (mut mix, mut phase) = ([0.0f32; 1024], 0.0);
        mix_beep(&mut mix, &mut phase, 1.0);
        assert!(mix.iter().any(|v| v.abs() > 0.15) && mix.iter().all(|v| v.abs() < 0.3));
        mix = [0.0; 1024];
        mix_beep(&mut mix, &mut phase, 1.0);
        assert!(mix[0] != 0.0 || mix[2] != 0.0);
        assert_eq!(mix[800..], [0.0; 224]);
        mix = [0.0; 1024];
        mix_beep(&mut mix, &mut phase, 1.0);
        assert_eq!(mix, [0.0; 1024]);
    }

    #[test]
    fn a_stopped_drone_goes_quiet_without_a_click() {
        let (mut mix, mut gain) = ([1.0f32; 1024], 1.0);
        fade(&mut mix, &mut gain, true);
        assert!(mix[0] > 0.99 && mix[1000..] == [0.0; 24]);
        for _ in 0..20 {
            mix = [1.0; 1024];
            fade(&mut mix, &mut gain, false);
        }
        assert_eq!(mix, [1.0; 1024]);
    }

    #[test]
    fn pcm_conversion_clamps_and_cleans() {
        let mut d = [0i16; 5];
        to_pcm(&[0.0, 1.0, -1.0, 2.0, f32::NAN], &mut d);
        assert_eq!(d, [0, 32767, -32767, 32767, 0]);
    }
}

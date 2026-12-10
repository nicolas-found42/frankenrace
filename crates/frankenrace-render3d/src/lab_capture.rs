//! Non-blocking Physics Lab video (30 fps 1280px MP4 via ffmpeg) & keyframe JPG
//! encoder (5 fps 960px + full-res marker frames).

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::JoinHandle;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, RgbaImage};

pub struct CaptureFrameMsg {
    pub sim_tick: u64,
    pub render_frame: u64,
    pub is_marker: bool,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct LabVideoEncoder {
    tx: Option<SyncSender<CaptureFrameMsg>>,
    worker: Option<JoinHandle<()>>,
    dropped_frames: Arc<AtomicU64>,
    encoded_jpgs: Arc<AtomicU64>,
    encoded_video_frames: Arc<AtomicU64>,
}

impl LabVideoEncoder {
    pub fn start(session_dir: &Path, frames_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(frames_dir)
            .map_err(|e| format!("create frames dir {}: {e}", frames_dir.display()))?;
        let (tx, rx) = mpsc::sync_channel::<CaptureFrameMsg>(4);
        let dropped_frames = Arc::new(AtomicU64::new(0));
        let encoded_jpgs = Arc::new(AtomicU64::new(0));
        let encoded_video_frames = Arc::new(AtomicU64::new(0));

        let mp4_path = session_dir.join("session.mp4");
        let frames_dir = frames_dir.to_path_buf();
        let jpg_counter = Arc::clone(&encoded_jpgs);
        let vid_counter = Arc::clone(&encoded_video_frames);

        let worker = std::thread::Builder::new()
            .name("frankenrace-lab-video".into())
            .spawn(move || {
                let mut ff: Option<(Child, ChildStdin, u32, u32)> = None;
                let mut last_jpg_tick: Option<u64> = None;
                let mut last_vid_tick: Option<u64> = None;

                while let Ok(msg) = rx.recv() {
                    let Some(img) = RgbaImage::from_raw(msg.width, msg.height, msg.rgba) else {
                        continue;
                    };

                    // Full-res marker JPG
                    if msg.is_marker {
                        let marker_path = frames_dir.join(format!("m{:07}.jpg", msg.sim_tick));
                        if save_rgb_jpeg(&img, &marker_path, 92).is_ok() {
                            jpg_counter.fetch_add(1, Ordering::Relaxed);
                        }
                    }

                    // 5 fps (every 24 ticks at 120 Hz) 960px JPG
                    let due_jpg = last_jpg_tick
                        .is_none_or(|prev| msg.sim_tick.saturating_sub(prev) >= 24);
                    if due_jpg {
                        last_jpg_tick = Some(msg.sim_tick);
                        let target_w = 960.min(msg.width.max(2));
                        let target_h = ((u64::from(msg.height) * u64::from(target_w))
                            / u64::from(msg.width.max(1)))
                        .max(2) as u32;
                        let resized = image::imageops::resize(
                            &img,
                            target_w,
                            target_h,
                            FilterType::Triangle,
                        );
                        let jpg_path = frames_dir.join(format!("f{:07}.jpg", msg.sim_tick));
                        if save_rgb_jpeg(&resized, &jpg_path, 85).is_ok() {
                            jpg_counter.fetch_add(1, Ordering::Relaxed);
                        }
                    }

                    // 30 fps (every 4 ticks at 120 Hz) 1280px MP4 via ffmpeg
                    let due_vid = last_vid_tick
                        .is_none_or(|prev| msg.sim_tick.saturating_sub(prev) >= 4);
                    if due_vid {
                        last_vid_tick = Some(msg.sim_tick);
                        let vw = 1280u32;
                        let vh = (((u64::from(msg.height) * u64::from(vw))
                            / u64::from(msg.width.max(1)))
                        .max(2) as u32)
                            & !1;
                        if ff.is_none() {
                            ff = spawn_ffmpeg(&mp4_path, vw, vh);
                        }
                        if let Some((_, ref mut stdin, ew, eh)) = ff {
                            let vframe = if msg.width == ew && msg.height == eh {
                                img
                            } else {
                                image::imageops::resize(&img, ew, eh, FilterType::Triangle)
                            };
                            if stdin.write_all(vframe.as_raw()).is_ok() {
                                vid_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }

                if let Some((mut child, stdin, _, _)) = ff {
                    drop(stdin);
                    let _ = child.wait();
                }
            })
            .map_err(|e| format!("spawn lab-video thread: {e}"))?;

        Ok(Self {
            tx: Some(tx),
            worker: Some(worker),
            dropped_frames,
            encoded_jpgs,
            encoded_video_frames,
        })
    }

    pub fn try_send(&self, msg: CaptureFrameMsg) -> bool {
        let Some(tx) = &self.tx else {
            return false;
        };
        match tx.try_send(msg) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.dropped_frames.fetch_add(1, Ordering::Relaxed);
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    pub fn send_blocking(&self, msg: CaptureFrameMsg) -> bool {
        let Some(tx) = &self.tx else {
            return false;
        };
        tx.send(msg).is_ok()
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_frames.load(Ordering::Relaxed)
    }

    pub fn jpg_count(&self) -> u64 {
        self.encoded_jpgs.load(Ordering::Relaxed)
    }

    pub fn video_frame_count(&self) -> u64 {
        self.encoded_video_frames.load(Ordering::Relaxed)
    }

    pub fn finish(&mut self) {
        self.tx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LabVideoEncoder {
    fn drop(&mut self) {
        self.finish();
    }
}

fn save_rgb_jpeg(rgba: &RgbaImage, path: &PathBuf, quality: u8) -> Result<(), String> {
    let rgb = image::DynamicImage::ImageRgba8(rgba.clone()).to_rgb8();
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let mut enc = JpegEncoder::new_with_quality(&mut writer, quality);
    enc.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        ColorType::Rgb8.into(),
    )
    .map_err(|e| format!("jpeg encode {}: {e}", path.display()))?;
    writer.flush().map_err(|e| format!("flush {}: {e}", path.display()))
}

fn spawn_ffmpeg(mp4_path: &Path, width: u32, height: u32) -> Option<(Child, ChildStdin, u32, u32)> {
    let mut child = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &format!("{width}x{height}"),
            "-framerate",
            "30",
            "-i",
            "pipe:0",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(mp4_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    Some((child, stdin, width, height))
}

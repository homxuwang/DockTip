//! Low-CPU frame cache (in-memory LRU + compact RLE disk persistence).
//! Inspired by CatCursor-Windows' frame_cache.h: avoids repeated D3D11 GPU rendering
//! and staging readback for steady looping poses (walk, run, sit, sleep, play).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::AppConfig;
use crate::maths::{frac, PI};
use crate::pose::{Act, Animator};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameKey {
    pub style_idx: u8,
    pub act_code: u8,
    pub toy_code: u8,
    pub dir_bucket: u8,
    pub frame_bucket: u8,
    pub scale_q: u16,
}

impl FrameKey {
    /// Quantize a steady looping animation state into a discrete cache key.
    /// Returns None for transient / one-shot actions (e.g., Meow, Purr, Wake) so they stay 100% live.
    pub fn from_animator(style_idx: usize, a: &Animator, scale: f32) -> Option<Self> {
        let (act_code, frame_bucket, dir_buckets) = match a.act {
            Act::Walk => (1u8, (frac(a.phase) * 24.0) as u8 % 24, 16),
            Act::Run => (2u8, (frac(a.phase) * 20.0) as u8 % 20, 16),
            Act::Idle => (3u8, (frac(a.time * 0.45) * 16.0) as u8 % 16, 12),
            Act::Sit => (4u8, (frac(a.time * 0.35) * 16.0) as u8 % 16, 12),
            Act::Sleep if a.t > 1.2 => (5u8, (frac((a.t - 1.2) / 2.8) * 18.0) as u8 % 18, 8),
            Act::Play => (6u8, (frac(a.toy_time / 3.2) * 32.0) as u8 % 32, 8),
            _ => return None,
        };
        let norm_h = frac((a.heading + PI) / (2.0 * PI));
        let dir_bucket = (norm_h * dir_buckets as f32).round() as u8 % dir_buckets;
        let scale_q = (scale * 100.0).round().clamp(20.0, 1000.0) as u16;
        Some(Self {
            style_idx: style_idx as u8,
            act_code,
            toy_code: if a.act == Act::Play { a.toy as u8 } else { 0 },
            dir_bucket,
            frame_bucket,
            scale_q,
        })
    }

    pub fn disk_name(self) -> String {
        format!(
            "f_{}_{}_{}_{}_{}_{}.rle",
            self.style_idx, self.act_code, self.toy_code, self.dir_bucket, self.frame_bucket, self.scale_q
        )
    }
}

/// Tight-cropped premultiplied BGRA frame relative to the full canvas origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedFrame {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

impl CachedFrame {
    pub fn bytes(&self) -> usize {
        self.bgra.len()
    }
}

/// Compact 32-bit pixel RLE encoder (collapses transparent runs to 5 bytes, ideal for cat sprites).
/// Format: magic "DTR1" (4B) + x0(i32) + y0(i32) + w(i32) + h(i32) + sequence of [count: u16, B, G, R, A].
pub fn encode_rle(frame: &CachedFrame) -> Vec<u8> {
    let mut out = Vec::with_capacity(20 + frame.bgra.len() / 4);
    out.extend_from_slice(b"DTR1");
    out.extend_from_slice(&frame.x0.to_le_bytes());
    out.extend_from_slice(&frame.y0.to_le_bytes());
    out.extend_from_slice(&frame.w.to_le_bytes());
    out.extend_from_slice(&frame.h.to_le_bytes());

    let mut chunks = frame.bgra.chunks_exact(4);
    if let Some(first) = chunks.next() {
        let mut cur = [first[0], first[1], first[2], first[3]];
        let mut run: u16 = 1;
        for px in chunks {
            let p = [px[0], px[1], px[2], px[3]];
            if p == cur && run < u16::MAX {
                run += 1;
            } else {
                out.extend_from_slice(&run.to_le_bytes());
                out.extend_from_slice(&cur);
                cur = p;
                run = 1;
            }
        }
        out.extend_from_slice(&run.to_le_bytes());
        out.extend_from_slice(&cur);
    }
    out
}

pub fn decode_rle(data: &[u8]) -> Option<CachedFrame> {
    if data.len() < 20 || &data[0..4] != b"DTR1" {
        return None;
    }
    let x0 = i32::from_le_bytes(data[4..8].try_into().ok()?);
    let y0 = i32::from_le_bytes(data[8..12].try_into().ok()?);
    let w = i32::from_le_bytes(data[12..16].try_into().ok()?);
    let h = i32::from_le_bytes(data[16..20].try_into().ok()?);
    if w <= 0 || h <= 0 || w > 2048 || h > 2048 {
        return None;
    }
    let expected = (w as usize) * (h as usize) * 4;
    let mut bgra = Vec::with_capacity(expected);
    let mut pos = 20;
    while pos + 6 <= data.len() {
        let run = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        let px = &data[pos + 2..pos + 6];
        pos += 6;
        if bgra.len() + run * 4 > expected {
            return None;
        }
        for _ in 0..run {
            bgra.extend_from_slice(px);
        }
    }
    if bgra.len() != expected {
        return None;
    }
    Some(CachedFrame { x0, y0, w, h, bgra })
}

struct Entry {
    frame: CachedFrame,
    last_use: u64,
}

pub struct FrameCache {
    pub enabled: bool,
    dir: Option<PathBuf>,
    entries: HashMap<FrameKey, Entry>,
    used_bytes: usize,
    budget_bytes: usize,
    max_entries: usize,
    tick: u64,
    disk_writes: usize,
}

impl FrameCache {
    pub fn new(enabled: bool, disk_dir: Option<PathBuf>) -> Self {
        if let Some(ref d) = disk_dir {
            let _ = fs::create_dir_all(d);
        }
        Self {
            enabled,
            dir: disk_dir,
            entries: HashMap::new(),
            used_bytes: 0,
            budget_bytes: 24 * 1024 * 1024, // 24 MB memory cap
            max_entries: 512,
            tick: 0,
            disk_writes: 0,
        }
    }

    pub fn default_disk_dir() -> PathBuf {
        AppConfig::data_dir().join("frame-cache-v1")
    }

    pub fn clear_memory(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&mut self, key: FrameKey) -> Option<&CachedFrame> {
        if !self.enabled {
            return None;
        }
        if self.entries.contains_key(&key) {
            self.tick += 1;
            let e = self.entries.get_mut(&key).unwrap();
            e.last_use = self.tick;
            return Some(&e.frame);
        }
        // Try loading from local RLE disk cache
        if let Some(ref dir) = self.dir {
            let path = dir.join(key.disk_name());
            if let Ok(bytes) = fs::read(&path) {
                if let Some(frame) = decode_rle(&bytes) {
                    self.insert_memory(key, frame);
                    return self.entries.get(&key).map(|e| &e.frame);
                }
            }
        }
        None
    }

    pub fn put(&mut self, key: FrameKey, frame: CachedFrame) {
        if !self.enabled || frame.bytes() > self.budget_bytes / 4 {
            return;
        }
        if let Some(ref dir) = self.dir {
            // Cap disk writes per session so cache stays lean
            if self.disk_writes < 800 {
                let path = dir.join(key.disk_name());
                if !Path::new(&path).exists() {
                    let encoded = encode_rle(&frame);
                    if fs::write(&path, encoded).is_ok() {
                        self.disk_writes += 1;
                    }
                }
            }
        }
        self.insert_memory(key, frame);
    }

    fn insert_memory(&mut self, key: FrameKey, frame: CachedFrame) {
        let size = frame.bytes();
        if let Some(old) = self.entries.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(old.frame.bytes());
        }
        self.used_bytes += size;
        self.tick += 1;
        self.entries.insert(
            key,
            Entry {
                frame,
                last_use: self.tick,
            },
        );
        self.evict_if_needed();
    }

    fn evict_if_needed(&mut self) {
        while self.entries.len() > self.max_entries || self.used_bytes > self.budget_bytes {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_use)
                .map(|(k, _)| *k);
            if let Some(k) = oldest {
                if let Some(removed) = self.entries.remove(&k) {
                    self.used_bytes = self.used_bytes.saturating_sub(removed.frame.bytes());
                }
            } else {
                break;
            }
        }
    }
}

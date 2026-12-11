//! The WebM byte stream format (W3C, https://w3c.github.io/mse-byte-stream-format-webm/) on the
//! Matroska / EBML specifications (RFC 8794, RFC 9559): an initialization segment is the EBML
//! header and the Segment's elements up to its Tracks; a media segment is a Cluster.
//!
//! Elements a frame does not need (SeekHead, Cues, Tags, Chapters, Void...) are skipped as their
//! bytes come, never kept whole; a Cluster or a Segment of unknown size ends where the next
//! element of its parent's level begins.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{bad, Bytes, Codec, Frame, InitSegment, Kind, ParseError, Segment, Time, Track};

const EBML: u64 = 0x1A45_DFA3;
const DOC_TYPE: u64 = 0x4282;
const SEGMENT: u64 = 0x1853_8067;
const INFO: u64 = 0x1549_A966;
const TIMECODE_SCALE: u64 = 0x2A_D7B1;
const DURATION: u64 = 0x4489;
const TRACKS: u64 = 0x1654_AE6B;
const TRACK_ENTRY: u64 = 0xAE;
const TRACK_NUMBER: u64 = 0xD7;
const TRACK_TYPE: u64 = 0x83;
const CODEC_ID: u64 = 0x86;
const CODEC_PRIVATE: u64 = 0x63A2;
const DEFAULT_DURATION: u64 = 0x23_E383;
const LANGUAGE: u64 = 0x22_B59C;
const NAME: u64 = 0x536E;
const VIDEO: u64 = 0xE0;
const PIXEL_WIDTH: u64 = 0xB0;
const PIXEL_HEIGHT: u64 = 0xBA;
const AUDIO: u64 = 0xE1;
const SAMPLING_FREQUENCY: u64 = 0xB5;
const CHANNELS: u64 = 0x9F;
const CONTENT_ENCODINGS: u64 = 0x6D80;
const CLUSTER: u64 = 0x1F43_B675;
const TIMECODE: u64 = 0xE7;
const SIMPLE_BLOCK: u64 = 0xA3;
const BLOCK_GROUP: u64 = 0xA0;
const BLOCK: u64 = 0xA1;
const BLOCK_DURATION: u64 = 0x9B;
const REFERENCE_BLOCK: u64 = 0xFB;
const VOID: u64 = 0xEC;
const CRC32: u64 = 0xBF;

/// Elements are kept whole only up to this (a block, the Tracks): more is a broken stream.
const LARGEST: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Level {
    #[default]
    Top,
    Segment,
    Cluster,
}

#[derive(Default)]
pub struct Reader {
    bytes: Bytes,
    /// The stream offset of the first byte kept.
    pos: u64,
    level: Level,
    /// Bytes still to be dropped of an element skipped.
    skip: u64,
    cluster_end: Option<u64>,
    cluster_time: Option<i64>,
    /// Nanoseconds a timecode unit (Info's TimecodeScale; 1 ms when not given).
    scale: u64,
    tracks: Vec<Track>,
    /// A frame whose length is known only when the next one of its track comes.
    waiting: HashMap<u64, Frame>,
    last_duration: HashMap<u64, Time>,
    duration: Option<Time>,
}

impl Reader {
    pub fn reset(&mut self) {
        self.bytes.clear();
        self.level = match self.level {
            Level::Top => Level::Top,
            _ => Level::Segment,
        };
        self.skip = 0;
        self.cluster_end = None;
        self.cluster_time = None;
        self.waiting.clear();
    }

    pub fn in_media_segment(&self) -> bool {
        self.level == Level::Cluster
    }

    pub fn kept(&self) -> usize {
        self.bytes.len()
    }

    fn eat(&mut self, n: usize) {
        self.bytes.eat(n);
        self.pos += n as u64;
    }

    pub fn push(&mut self, data: &[u8]) -> Result<Vec<Segment>, ParseError> {
        self.bytes.add(data);
        let mut out = Vec::new();
        let mut frames = Vec::new();
        loop {
            if self.skip > 0 {
                let n = (self.skip as usize).min(self.bytes.len());
                self.eat(n);
                self.skip -= n as u64;
                if self.skip > 0 {
                    break;
                }
            }
            if self.level == Level::Cluster && self.cluster_end.is_some_and(|end| self.pos >= end) {
                self.end_cluster(&mut frames);
                continue;
            }
            let Some((id, size, head)) = header(self.bytes.get())? else {
                break;
            };
            // A child of a Cluster of known size ends inside it: one that runs past its end
            // means the bytes are broken (a cut or overwritten stream), not a longer element.
            let past = |end: u64| size.is_none_or(|s| self.pos + head as u64 + s > end);
            if self.level == Level::Cluster && self.cluster_end.is_some_and(past) {
                return bad("WebM: an element past the end of its Cluster");
            }
            match self.level {
                Level::Top => match id {
                    EBML => {
                        let Some(body) = self.whole(size, head)? else { break };
                        let doc = children(body)?
                            .find(|(i, _)| *i == DOC_TYPE)
                            .map(|(_, b)| string(b));
                        if let Some(doc) = doc {
                            if doc != "webm" && doc != "matroska" {
                                return bad(format!("not WebM: DocType {doc}"));
                            }
                        }
                        self.eat(head + size.unwrap_or(0) as usize);
                    },
                    SEGMENT => {
                        self.eat(head);
                        self.level = Level::Segment;
                        self.scale = 1_000_000;
                        self.tracks.clear();
                        self.duration = None;
                    },
                    VOID | CRC32 => self.skip_element(size, head)?,
                    _ => return bad(format!("WebM: element {id:X} where the EBML header or Segment belongs")),
                },
                Level::Segment => match id {
                    EBML => self.level = Level::Top,
                    SEGMENT => self.level = Level::Top,
                    INFO => {
                        let Some(body) = self.whole(size, head)? else { break };
                        let (scale, duration) = info(body)?;
                        self.scale = scale;
                        self.duration = duration;
                        self.eat(head + size.unwrap_or(0) as usize);
                    },
                    TRACKS => {
                        let Some(body) = self.whole(size, head)? else { break };
                        let tracks = tracks(body)?;
                        self.eat(head + size.unwrap_or(0) as usize);
                        if tracks.is_empty() {
                            return bad("WebM: Tracks without a track");
                        }
                        self.tracks = tracks.clone();
                        self.waiting.clear();
                        self.last_duration.clear();
                        let duration = self.duration.map(|d| d * self.scale as Time / 1_000_000);
                        out.extend(flush(&mut frames));
                        out.push(Segment::Init(InitSegment { tracks, duration }));
                    },
                    CLUSTER => {
                        if self.tracks.is_empty() {
                            return bad("WebM: a Cluster before the initialization segment");
                        }
                        self.eat(head);
                        self.level = Level::Cluster;
                        self.cluster_end = size.map(|s| self.pos + s);
                        self.cluster_time = None;
                    },
                    _ => self.skip_element(size, head)?,
                },
                Level::Cluster => match id {
                    TIMECODE => {
                        let Some(body) = self.whole(size, head)? else { break };
                        self.cluster_time = Some(uint(body) as i64);
                        self.eat(head + size.unwrap_or(0) as usize);
                    },
                    SIMPLE_BLOCK | BLOCK_GROUP => {
                        let Some(body) = self.whole(size, head)? else { break };
                        let body: Vec<u8> = body.to_vec();
                        self.eat(head + body.len());
                        if id == SIMPLE_BLOCK {
                            self.block(&body, true, None, false, &mut frames)?;
                        } else {
                            let mut block = None;
                            let mut duration = None;
                            let mut referenced = false;
                            for (i, b) in children(&body)? {
                                match i {
                                    BLOCK => block = Some(b),
                                    BLOCK_DURATION => duration = Some(uint(b)),
                                    REFERENCE_BLOCK => referenced = true,
                                    _ => {},
                                }
                            }
                            let Some(block) = block else {
                                return bad("WebM: a BlockGroup without a Block");
                            };
                            self.block(block, false, duration, !referenced, &mut frames)?;
                        }
                    },
                    _ if self.cluster_end.is_none() && ends_cluster(id) => {
                        self.end_cluster(&mut frames);
                    },
                    _ => self.skip_element(size, head)?,
                },
            }
        }
        out.extend(flush(&mut frames));
        Ok(out)
    }

    /// The body of an element when all of it has come.
    fn whole(&self, size: Option<u64>, head: usize) -> Result<Option<&[u8]>, ParseError> {
        let Some(size) = size else {
            return bad("WebM: an element of unknown size where one of known size belongs");
        };
        if size > LARGEST {
            return bad(format!("WebM: an element of {size} bytes"));
        }
        let buf = self.bytes.get();
        Ok(buf.get(head..head + size as usize))
    }

    fn skip_element(&mut self, size: Option<u64>, head: usize) -> Result<(), ParseError> {
        let Some(size) = size else {
            return bad("WebM: an element of unknown size skipped");
        };
        self.eat(head);
        self.skip = size;
        Ok(())
    }

    fn end_cluster(&mut self, frames: &mut Vec<Frame>) {
        let mut left: Vec<Frame> = self.waiting.drain().map(|(_, f)| f).collect();
        left.sort_by_key(|f| f.dts);
        for mut f in left {
            f.duration = self.estimate(f.track);
            frames.push(f);
        }
        self.level = Level::Segment;
        self.cluster_end = None;
        self.cluster_time = None;
    }

    fn estimate(&self, track: u64) -> Time {
        if let Some(d) = self.last_duration.get(&track) {
            return *d;
        }
        let t = self.tracks.iter().find(|t| t.id == track);
        if let Some(d) = t.and_then(|t| t.default_duration) {
            return d;
        }
        match t.map(|t| t.kind) {
            Some(Kind::Audio) => 20_000_000,
            _ => 33_333_333,
        }
    }

    fn block(
        &mut self,
        b: &[u8],
        simple: bool,
        duration: Option<u64>,
        group_key: bool,
        frames: &mut Vec<Frame>,
    ) -> Result<(), ParseError> {
        let Some((track, n)) = vint(b) else {
            return bad("WebM: a block too short");
        };
        let Some(track) = track else {
            return bad("WebM: a block's track number");
        };
        if b.len() < n + 3 {
            return bad("WebM: a block too short");
        }
        let rel = i16::from_be_bytes([b[n], b[n + 1]]) as i64;
        let flags = b[n + 2];
        let Some(cluster) = self.cluster_time else {
            return bad("WebM: a block before its Cluster's Timecode");
        };
        let Some(t) = self.tracks.iter().find(|t| t.id == track) else {
            // A block of a track the Tracks did not name: not to be played.
            return Ok(());
        };
        let kind = t.kind;
        let default = t.default_duration;
        let key = kind == Kind::Audio || if simple { flags & 0x80 != 0 } else { group_key };
        let lace = laces(&b[n + 3..], (flags >> 1) & 3)?;
        let pts = (cluster + rel).saturating_mul(self.scale as i64);
        let total = duration.map(|d| (d as i64).saturating_mul(self.scale as i64));
        let count = lace.len() as i64;
        let each = match (total, default) {
            (Some(t), _) if count > 0 => Some(t / count),
            (None, Some(d)) => Some(d),
            _ => None,
        };
        for (i, data) in lace.into_iter().enumerate() {
            let pts = pts + each.unwrap_or(0) * i as i64;
            let frame = Frame {
                track,
                pts,
                dts: pts,
                duration: each.unwrap_or(0),
                key,
                data: Arc::from(data),
            };
            if let Some(mut before) = self.waiting.remove(&track) {
                let d = frame.dts - before.dts;
                before.duration = if d > 0 { d } else { self.estimate(track) };
                self.last_duration.insert(track, before.duration);
                frames.push(before);
            }
            if each.is_some() {
                self.last_duration.insert(track, frame.duration);
                frames.push(frame);
            } else {
                self.waiting.insert(track, frame);
            }
        }
        Ok(())
    }
}

fn flush(frames: &mut Vec<Frame>) -> Option<Segment> {
    if frames.is_empty() {
        None
    } else {
        Some(Segment::Frames(std::mem::take(frames)))
    }
}

/// Whether an element ends a Cluster of unknown size: one of the Segment's or the top level.
fn ends_cluster(id: u64) -> bool {
    matches!(
        id,
        CLUSTER | EBML | SEGMENT | INFO | TRACKS | 0x1C53_BB6B | 0x114D_9B74 | 0x1254_C367 | 0x1043_A770 | 0x1941_A469
    )
}

/// An element's ID (its marker kept) and size (None: unknown), and the length of both, or
/// None when not all of the header has come.
fn header(b: &[u8]) -> Result<Option<(u64, Option<u64>, usize)>, ParseError> {
    let Some(&first) = b.first() else { return Ok(None) };
    let len = first.leading_zeros() as usize + 1;
    if len > 4 {
        return bad(format!("WebM: an element ID starting {first:#x}"));
    }
    if b.len() < len {
        return Ok(None);
    }
    let id = b[..len].iter().fold(0u64, |a, &x| a << 8 | x as u64);
    let Some((size, n)) = vint(&b[len..]) else {
        if b.len() >= len + 8 {
            return bad("WebM: an element size");
        }
        return Ok(None);
    };
    Ok(Some((id, size, len + n)))
}

/// A variable-size integer (RFC 8794 4): its value without the marker (None when all its value
/// bits are 1: unknown) and its length; None when not all of it has come or it is broken.
fn vint(b: &[u8]) -> Option<(Option<u64>, usize)> {
    let first = *b.first()?;
    if first == 0 {
        return None;
    }
    let len = first.leading_zeros() as usize + 1;
    if b.len() < len {
        return None;
    }
    let mask = if len == 8 { 0 } else { 0xFFu8 >> len };
    let mut v = (first & mask) as u64;
    for &x in &b[1..len] {
        v = v << 8 | x as u64;
    }
    let all = (1u64 << (7 * len)) - 1;
    Some((if v == all { None } else { Some(v) }, len))
}

/// The children of an element's body.
fn children(body: &[u8]) -> Result<impl Iterator<Item = (u64, &[u8])>, ParseError> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let Some((id, Some(size), head)) = header(&body[at..])? else {
            return bad("WebM: a child element cut short");
        };
        let start = at + head;
        let end = start.checked_add(size as usize).filter(|&e| e <= body.len());
        let Some(end) = end else {
            return bad("WebM: a child element longer than its parent");
        };
        out.push((id, &body[start..end]));
        at = end;
    }
    Ok(out.into_iter())
}

fn uint(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0u64, |a, &x| a << 8 | x as u64)
}

fn float(b: &[u8]) -> f64 {
    match b.len() {
        4 => f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64,
        8 => f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        _ => 0.0,
    }
}

fn string(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// Info: the timecode scale and the duration in timecode units.
fn info(body: &[u8]) -> Result<(u64, Option<Time>), ParseError> {
    let mut scale = 1_000_000;
    let mut duration = None;
    for (id, b) in children(body)? {
        match id {
            TIMECODE_SCALE => scale = uint(b).max(1),
            DURATION => {
                let d = float(b);
                if d.is_finite() && d > 0.0 {
                    duration = Some(d as Time);
                }
            },
            _ => {},
        }
    }
    Ok((scale, duration))
}

fn tracks(body: &[u8]) -> Result<Vec<Track>, ParseError> {
    let mut out = Vec::new();
    for (id, entry) in children(body)? {
        if id != TRACK_ENTRY {
            continue;
        }
        let mut number = None;
        let mut kind = None;
        let mut codec = String::new();
        let mut t = Track::new(0, Kind::Video, Codec::Vp9);
        for (id, b) in children(entry)? {
            match id {
                TRACK_NUMBER => number = Some(uint(b)),
                TRACK_TYPE => {
                    kind = match uint(b) {
                        1 => Some(Kind::Video),
                        2 => Some(Kind::Audio),
                        0x11 => Some(Kind::Text),
                        _ => None,
                    }
                },
                CODEC_ID => codec = string(b),
                CODEC_PRIVATE => t.private = b.to_vec(),
                DEFAULT_DURATION => {
                    let d = uint(b) as Time;
                    t.default_duration = (d > 0).then_some(d);
                },
                LANGUAGE => t.language = string(b),
                NAME => t.label = string(b),
                VIDEO => {
                    for (id, b) in children(b)? {
                        match id {
                            PIXEL_WIDTH => t.width = uint(b) as u32,
                            PIXEL_HEIGHT => t.height = uint(b) as u32,
                            _ => {},
                        }
                    }
                },
                AUDIO => {
                    for (id, b) in children(b)? {
                        match id {
                            SAMPLING_FREQUENCY => t.rate = float(b) as u32,
                            CHANNELS => t.channels = uint(b) as u32,
                            _ => {},
                        }
                    }
                },
                CONTENT_ENCODINGS => return bad("WebM: encrypted or compressed tracks are not played"),
                _ => {},
            }
        }
        let (Some(number), Some(kind)) = (number, kind) else { continue };
        t.id = number;
        t.kind = kind;
        t.codec = match codec.as_str() {
            "V_VP8" => Codec::Vp8,
            "V_VP9" => Codec::Vp9,
            "V_AV1" => Codec::Av1,
            "V_MPEG4/ISO/AVC" => Codec::H264,
            "V_MPEGH/ISO/HEVC" => Codec::H265,
            "A_OPUS" => Codec::Opus,
            "A_VORBIS" => Codec::Vorbis,
            "A_MPEG/L3" => Codec::Mp3,
            "A_FLAC" => Codec::Flac,
            c if c.starts_with("A_AAC") => Codec::Aac,
            c => Codec::Other(c.to_string()),
        };
        if t.channels == 0 && kind == Kind::Audio {
            t.channels = 1;
        }
        out.push(t);
    }
    Ok(out)
}

/// A block's frames, by its lacing (Matroska 10.3): none, Xiph (1), fixed-size (2), EBML (3).
fn laces(b: &[u8], lacing: u8) -> Result<Vec<&[u8]>, ParseError> {
    if lacing == 0 {
        return Ok(vec![b]);
    }
    let Some((&count, mut rest)) = b.split_first() else {
        return bad("WebM: a laced block without its count");
    };
    let n = count as usize + 1;
    let mut sizes = Vec::with_capacity(n);
    match lacing {
        1 => {
            for _ in 0..n - 1 {
                let mut size = 0usize;
                loop {
                    let Some((&x, r)) = rest.split_first() else {
                        return bad("WebM: Xiph lacing cut short");
                    };
                    rest = r;
                    size += x as usize;
                    if x != 255 {
                        break;
                    }
                }
                sizes.push(size);
            }
        },
        3 => {
            let Some((Some(first), len)) = vint(rest) else {
                return bad("WebM: EBML lacing");
            };
            rest = &rest[len..];
            let mut size = first as i64;
            sizes.push(first as usize);
            for _ in 1..n - 1 {
                let Some((Some(v), len)) = vint(rest) else {
                    return bad("WebM: EBML lacing");
                };
                rest = &rest[len..];
                let bias = (1i64 << (7 * len - 1)) - 1;
                size += v as i64 - bias;
                if size < 0 {
                    return bad("WebM: EBML lacing below zero");
                }
                sizes.push(size as usize);
            }
        },
        _ => {
            if rest.len() % n != 0 {
                return bad("WebM: fixed lacing that does not divide");
            }
            sizes = vec![rest.len() / n; n - 1];
        },
    }
    let used: usize = sizes.iter().sum();
    if used > rest.len() {
        return bad("WebM: laces longer than their block");
    }
    let mut out = Vec::with_capacity(n);
    let mut at = 0;
    for s in sizes {
        out.push(&rest[at..at + s]);
        at += s;
    }
    out.push(&rest[at..]);
    Ok(out)
}

/// Writes WebM for the tests: what a muxer gives, element by element.
#[cfg(test)]
pub(crate) mod write {
    pub fn size(n: u64) -> Vec<u8> {
        for len in 1..=8u32 {
            if n < (1u64 << (7 * len)) - 1 {
                let v = n | 1u64 << (7 * len);
                return v.to_be_bytes()[8 - len as usize..].to_vec();
            }
        }
        panic!("too big")
    }

    pub fn id(id: u64) -> Vec<u8> {
        let b = id.to_be_bytes();
        let skip = b.iter().position(|&x| x != 0).unwrap();
        b[skip..].to_vec()
    }

    pub fn el(i: u64, body: &[u8]) -> Vec<u8> {
        let mut v = id(i);
        v.extend(size(body.len() as u64));
        v.extend_from_slice(body);
        v
    }

    pub fn unknown(i: u64) -> Vec<u8> {
        let mut v = id(i);
        v.push(0xFF);
        v
    }

    pub fn uint(i: u64, n: u64) -> Vec<u8> {
        let b = n.to_be_bytes();
        let skip = b.iter().position(|&x| x != 0).unwrap_or(7);
        el(i, &b[skip..])
    }

    pub fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
        parts.concat()
    }

    /// EBML header + Segment of unknown size + Info + Tracks: a video track 1 (VP9) and an
    /// audio track 2 (Opus).
    pub fn init() -> Vec<u8> {
        let ebml = el(super::EBML, &el(super::DOC_TYPE, b"webm"));
        let info = el(super::INFO, &cat(&[uint(super::TIMECODE_SCALE, 1_000_000)]));
        let video = el(
            super::TRACK_ENTRY,
            &cat(&[
                uint(super::TRACK_NUMBER, 1),
                uint(super::TRACK_TYPE, 1),
                el(super::CODEC_ID, b"V_VP9"),
                el(super::VIDEO, &cat(&[uint(super::PIXEL_WIDTH, 640), uint(super::PIXEL_HEIGHT, 360)])),
            ]),
        );
        let audio = el(
            super::TRACK_ENTRY,
            &cat(&[
                uint(super::TRACK_NUMBER, 2),
                uint(super::TRACK_TYPE, 2),
                el(super::CODEC_ID, b"A_OPUS"),
                el(super::CODEC_PRIVATE, b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0"),
                el(
                    super::AUDIO,
                    &cat(&[el(super::SAMPLING_FREQUENCY, &48000f32.to_be_bytes()), uint(super::CHANNELS, 2)]),
                ),
            ]),
        );
        cat(&[ebml, unknown(super::SEGMENT), info, el(super::TRACKS, &cat(&[video, audio]))])
    }

    pub fn simple(track: u64, rel: i16, key: bool, data: &[u8]) -> Vec<u8> {
        let mut b = size(track);
        b.extend(rel.to_be_bytes());
        b.push(if key { 0x80 } else { 0 });
        b.extend_from_slice(data);
        el(super::SIMPLE_BLOCK, &b)
    }

    /// A Cluster at `time` ms with video frames every 40 ms (the first a key frame) and audio
    /// every 20 ms, for `ms` milliseconds; of known size or not.
    pub fn cluster(time: u64, ms: i16, known: bool) -> Vec<u8> {
        let mut body = uint(super::TIMECODE, time);
        let mut t = 0i16;
        while t < ms {
            if t % 40 == 0 {
                body.extend(simple(1, t, t == 0, &[0x11; 100]));
            }
            body.extend(simple(2, t, true, &[0x22; 30]));
            t += 20;
        }
        if known {
            el(super::CLUSTER, &body)
        } else {
            cat(&[unknown(super::CLUSTER), body])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::write::*;
    use super::*;

    fn read(r: &mut Reader, bytes: &[u8], piece: usize) -> (Vec<InitSegment>, Vec<Frame>) {
        let mut inits = Vec::new();
        let mut frames = Vec::new();
        for chunk in bytes.chunks(piece) {
            for s in r.push(chunk).unwrap() {
                match s {
                    Segment::Init(i) => inits.push(i),
                    Segment::Frames(f) => frames.extend(f),
                }
            }
        }
        (inits, frames)
    }

    #[test]
    fn init_and_a_cluster_give_tracks_and_frames() {
        let stream = cat(&[init(), cluster(0, 200, true)]);
        for piece in [stream.len(), 1000, 7, 1] {
            let mut r = Reader::default();
            let (inits, frames) = read(&mut r, &stream, piece);
            assert_eq!(inits.len(), 1, "piece {piece}");
            let tracks = &inits[0].tracks;
            assert_eq!(tracks.len(), 2);
            assert_eq!((tracks[0].kind, &tracks[0].codec), (Kind::Video, &Codec::Vp9));
            assert_eq!((tracks[0].width, tracks[0].height), (640, 360));
            assert_eq!((tracks[1].codec.clone(), tracks[1].rate, tracks[1].channels), (Codec::Opus, 48000, 2));
            assert!(tracks[1].private.starts_with(b"OpusHead"));
            let video: Vec<&Frame> = frames.iter().filter(|f| f.track == 1).collect();
            let audio: Vec<&Frame> = frames.iter().filter(|f| f.track == 2).collect();
            assert_eq!(video.len(), 5);
            assert_eq!(audio.len(), 10);
            assert!(video[0].key && !video[1].key);
            assert_eq!(video[1].pts, 40_000_000);
            assert!(video.iter().all(|f| f.duration == 40_000_000), "durations from the next frame, the last estimated");
            assert!(audio.iter().all(|f| f.duration == 20_000_000));
            assert_eq!(&*video[0].data, &[0x11; 100][..]);
            assert!(!r.in_media_segment(), "a Cluster of known size ends with its last byte");
            assert_eq!(r.kept(), 0);
        }
    }

    #[test]
    fn clusters_of_unknown_size_end_at_the_next() {
        let stream = cat(&[init(), cluster(0, 100, false), cluster(100, 100, false)]);
        let mut r = Reader::default();
        let (_, frames) = read(&mut r, &stream, 13);
        assert!(r.in_media_segment());
        let video: Vec<&Frame> = frames.iter().filter(|f| f.track == 1).collect();
        // the second cluster's last frame waits for its length
        assert_eq!(video.len(), 5);
        assert_eq!(video[3].pts, 100_000_000);
        assert_eq!(video[2].duration, 40_000_000, "the cluster ended: estimated");
    }

    #[test]
    fn a_new_init_segment_mid_stream_is_read() {
        let stream = cat(&[init(), cluster(0, 100, true), init(), cluster(100, 100, true)]);
        let mut r = Reader::default();
        let (inits, frames) = read(&mut r, &stream, 50);
        assert_eq!(inits.len(), 2);
        assert_eq!(frames.iter().filter(|f| f.track == 2).count(), 10);
    }

    #[test]
    fn skipped_elements_are_not_kept() {
        let cues = el(0x1C53_BB6B, &vec![0u8; 100_000]);
        let stream = cat(&[init(), cues, cluster(0, 40, true)]);
        let mut r = Reader::default();
        let mut most = 0;
        for c in stream.chunks(4096) {
            r.push(c).unwrap();
            most = most.max(r.kept());
        }
        assert!(most < 5000, "kept {most}");
    }

    #[test]
    fn broken_bytes_end_with_an_error_never_a_panic() {
        let good = cat(&[init(), cluster(0, 200, true)]);
        let mut seed = 12345u64;
        for _ in 0..2000 {
            let mut b = good.clone();
            for _ in 0..4 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let i = (seed >> 33) as usize % b.len();
                b[i] = (seed >> 13) as u8;
            }
            let mut r = Reader::default();
            let _ = r.push(&b);
        }
    }

    #[test]
    fn laces_are_split() {
        // Xiph: 3 frames of 2, 300 and the rest
        let mut b = vec![2u8, 2, 255, 45];
        b.extend(vec![1u8; 2 + 300 + 5]);
        let l = laces(&b, 1).unwrap();
        assert_eq!(l.iter().map(|x| x.len()).collect::<Vec<_>>(), vec![2, 300, 5]);
        // EBML: 3 frames, 10, then +2 (12), the rest
        let mut b = vec![2u8, 0x8A, 0xBF + 2];
        b.extend(vec![0u8; 10 + 12 + 4]);
        let l = laces(&b, 3).unwrap();
        assert_eq!(l.iter().map(|x| x.len()).collect::<Vec<_>>(), vec![10, 12, 4]);
        // fixed
        let l = laces(&[1, 9, 9, 8, 8], 2).unwrap();
        assert_eq!(l, vec![&[9u8, 9][..], &[8, 8][..]]);
    }
}

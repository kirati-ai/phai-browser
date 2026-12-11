//! The ISO BMFF byte stream format (W3C, https://w3c.github.io/mse-byte-stream-format-isobmff/)
//! on ISO/IEC 14496-12 (boxes), 14496-14 and 14496-15 (the sample entries): an initialization
//! segment is `ftyp` + `moov`; a media segment is a `moof` and the `mdat` after it.
//!
//! Boxes a frame does not need (`sidx`, `styp`, `free`, `emsg`, a lone `mdat`) are dropped as
//! their bytes come; a `moof` is kept until all of its `mdat` has come.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{bad, ticks, Bytes, Codec, Frame, InitSegment, Kind, ParseError, Segment, Track};

/// A box kept whole may be this big at most (a `moof` and its `mdat`): more is a broken stream.
const LARGEST: u64 = 256 << 20;

#[derive(Clone, Default)]
struct Defaults {
    duration: u32,
    size: u32,
    flags: u32,
}

struct Trak {
    track: Track,
    scale: u64,
    defaults: Defaults,
    /// Where the next fragment starts when it gives no `tfdt`.
    next: i128,
    /// The edit list (`elst`): (segment duration in the movie's timescale, media time in the
    /// track's, -1 for an empty edit).
    edits: Vec<(u64, i64)>,
    /// What the edit list moves every time by (ns): leading empty edits forward, the first
    /// edit's media time back (as Chrome reads it; WPT SourceBuffer-mp4-elst-empty-edit.html).
    shift: crate::Time,
}

#[derive(Default)]
pub struct Reader {
    bytes: Bytes,
    skip: u64,
    traks: Vec<Trak>,
    in_media: bool,
}

impl Reader {
    pub fn reset(&mut self) {
        self.bytes.clear();
        self.skip = 0;
        self.in_media = false;
    }

    pub fn in_media_segment(&self) -> bool {
        self.in_media
    }

    pub fn kept(&self) -> usize {
        self.bytes.len()
    }

    pub fn push(&mut self, data: &[u8]) -> Result<Vec<Segment>, ParseError> {
        self.bytes.add(data);
        let mut out = Vec::new();
        loop {
            if self.skip > 0 {
                let n = (self.skip as usize).min(self.bytes.len());
                self.bytes.eat(n);
                self.skip -= n as u64;
                if self.skip > 0 {
                    break;
                }
            }
            let buf = self.bytes.get();
            let Some((kind, size, head)) = box_header(buf)? else { break };
            match &kind {
                b"moov" => {
                    let Some(body) = whole(buf, size, head)? else { break };
                    let (traks, duration) = moov(body)?;
                    let tracks: Vec<Track> = traks.iter().map(|t| t.track.clone()).collect();
                    if tracks.is_empty() {
                        return bad("MP4: a moov without a track");
                    }
                    self.traks = traks;
                    self.bytes.eat(size as usize);
                    out.push(Segment::Init(InitSegment { tracks, duration }));
                },
                b"moof" => {
                    if self.traks.is_empty() {
                        return bad("MP4: a moof before the initialization segment");
                    }
                    self.in_media = true;
                    if size > LARGEST {
                        return bad("MP4: a moof too big");
                    }
                    let Some(next) = buf.get(size as usize..) else { break };
                    let Some((next_kind, next_size, next_head)) = box_header(next)? else { break };
                    if &next_kind != b"mdat" {
                        return bad("MP4: a moof without its mdat after it");
                    }
                    if size + next_size > LARGEST {
                        return bad("MP4: an mdat too big");
                    }
                    let Some(_) = whole(next, next_size, next_head)? else { break };
                    let all = &buf[..(size + next_size) as usize];
                    let mdat = (size as usize + next_head, all.len());
                    let frames = moof(&mut self.traks, all, head, mdat)?;
                    self.bytes.eat((size + next_size) as usize);
                    self.in_media = false;
                    if !frames.is_empty() {
                        out.push(Segment::Frames(frames));
                    }
                },
                // The other top-level boxes of ISO/IEC 14496-12 and 23009-1 are skipped; any
                // other type means the bytes are not ISO BMFF (a broken or cut stream), and
                // skipping a size read from them would swallow what follows.
                k if TOP_LEVEL.contains(k) => {
                    self.bytes.eat(head);
                    self.skip = size - head as u64;
                },
                k => return bad(format!("MP4: a top-level box {:?}", String::from_utf8_lossy(k))),
            }
        }
        Ok(out)
    }

}

/// The frames of a `moof` (at 0 of `all`) whose samples are in `all[mdat.0..mdat.1]`.
fn moof(traks: &mut [Trak], all: &[u8], head: usize, mdat: (usize, usize)) -> Result<Vec<Frame>, ParseError> {
    {
        let mut frames = Vec::new();
        for (kind, traf) in boxes(&all[head..])? {
            if &kind != b"traf" {
                continue;
            }
            let mut tfhd = None;
            let mut tfdt = None;
            let mut truns = Vec::new();
            for (kind, b) in boxes(traf)? {
                match &kind {
                    b"tfhd" => tfhd = Some(b),
                    b"tfdt" => {
                        let r = R(b);
                        tfdt = Some(if r.u8(0)? == 1 { r.u64(4)? as i128 } else { r.u32(4)? as i128 });
                    },
                    b"trun" => truns.push(b),
                    _ => {},
                }
            }
            let Some(tfhd) = tfhd else { return bad("MP4: a traf without its tfhd") };
            let r = R(tfhd);
            let flags = r.u32(0)? & 0xFF_FFFF;
            let id = r.u32(4)? as u64;
            let Some(t) = traks.iter_mut().find(|t| t.track.id == id) else {
                continue;
            };
            let mut at = 8;
            let mut base = 0i64;
            if flags & 0x1 != 0 {
                base = r.u64(at)? as i64;
                at += 8;
            }
            if flags & 0x2 != 0 {
                at += 4;
            }
            let mut d = t.defaults.clone();
            if flags & 0x8 != 0 {
                d.duration = r.u32(at)?;
                at += 4;
            }
            if flags & 0x10 != 0 {
                d.size = r.u32(at)?;
                at += 4;
            }
            if flags & 0x20 != 0 {
                d.flags = r.u32(at)?;
            }
            let mut dts = tfdt.unwrap_or(t.next);
            let mut pos: i64 = base;
            for trun in truns {
                let r = R(trun);
                let version = r.u8(0)?;
                let flags = r.u32(0)? & 0xFF_FFFF;
                let count = r.u32(4)? as usize;
                let mut at = 8;
                if flags & 0x1 != 0 {
                    pos = base + r.i32(at)? as i64;
                    at += 4;
                }
                let mut first = None;
                if flags & 0x4 != 0 {
                    first = Some(r.u32(at)?);
                    at += 4;
                }
                let per = [0x100, 0x200, 0x400, 0x800].iter().filter(|&&f| flags & f != 0).count() * 4;
                if count.saturating_mul(per) > trun.len() {
                    return bad("MP4: a trun with more samples than it holds");
                }
                for i in 0..count {
                    let mut duration = d.duration;
                    let mut size = d.size;
                    let mut sflags = if i == 0 { first.unwrap_or(d.flags) } else { d.flags };
                    let mut cto = 0i64;
                    if flags & 0x100 != 0 {
                        duration = r.u32(at)?;
                        at += 4;
                    }
                    if flags & 0x200 != 0 {
                        size = r.u32(at)?;
                        at += 4;
                    }
                    if flags & 0x400 != 0 {
                        sflags = r.u32(at)?;
                        at += 4;
                    }
                    if flags & 0x800 != 0 {
                        cto = if version == 0 { r.u32(at)? as i64 } else { r.i32(at)? as i64 };
                        at += 4;
                    }
                    let start = pos;
                    let end = pos + size as i64;
                    if start < mdat.0 as i64 || end > mdat.1 as i64 {
                        return bad("MP4: a sample outside its mdat");
                    }
                    pos = end;
                    let key = t.track.kind == Kind::Audio || (sflags >> 16) & 1 == 0;
                    let pts_ticks = dts + cto as i128;
                    let start_dts = ticks(dts, t.scale).saturating_add(t.shift);
                    let pts = ticks(pts_ticks, t.scale);
                    let length = ticks(pts_ticks + duration as i128, t.scale) - pts;
                    let pts = pts.saturating_add(t.shift);
                    frames.push(Frame {
                        track: id,
                        pts,
                        dts: start_dts,
                        duration: length,
                        key,
                        data: Arc::from(&all[start as usize..end as usize]),
                    });
                    dts += duration as i128;
                }
            }
            t.next = dts;
        }
        Ok(frames)
    }
}

/// A box's type, size (all of it) and header length; None when the header has not all come.
/// Top-level boxes a fragmented MP4 stream may carry besides moov and moof.
const TOP_LEVEL: &[[u8; 4]] = &[
    *b"ftyp", *b"styp", *b"sidx", *b"ssix", *b"prft", *b"emsg", *b"mdat", *b"free", *b"skip",
    *b"uuid", *b"meta", *b"meco", *b"pdin", *b"mfra", *b"udta",
];

fn box_header(b: &[u8]) -> Result<Option<([u8; 4], u64, usize)>, ParseError> {
    if b.len() < 8 {
        return Ok(None);
    }
    let size = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64;
    let kind = [b[4], b[5], b[6], b[7]];
    let (size, head) = match size {
        1 => {
            if b.len() < 16 {
                return Ok(None);
            }
            (u64::from_be_bytes(b[8..16].try_into().unwrap()), 16)
        },
        0 => return bad("MP4: a box to the end of the stream"),
        s => (s, 8),
    };
    if size < head as u64 {
        return bad("MP4: a box smaller than its header");
    }
    Ok(Some((kind, size, head)))
}

fn whole(b: &[u8], size: u64, head: usize) -> Result<Option<&[u8]>, ParseError> {
    if size > LARGEST {
        return bad(format!("MP4: a box of {size} bytes"));
    }
    Ok(b.get(head..size as usize))
}

/// The boxes in a box's body.
fn boxes(body: &[u8]) -> Result<Vec<([u8; 4], &[u8])>, ParseError> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 8 <= body.len() {
        let Some((kind, size, head)) = box_header(&body[at..])? else { break };
        let end = at.checked_add(size as usize).filter(|&e| e <= body.len());
        let Some(end) = end else {
            return bad("MP4: a box longer than its parent");
        };
        out.push((kind, &body[at + head..end]));
        at = end;
    }
    Ok(out)
}

fn child<'a>(body: &'a [u8], kind: &[u8; 4]) -> Result<Option<&'a [u8]>, ParseError> {
    Ok(boxes(body)?.into_iter().find(|(k, _)| k == kind).map(|(_, b)| b))
}

/// Reads big-endian numbers at offsets, an error past the end.
struct R<'a>(&'a [u8]);

impl R<'_> {
    fn get<const N: usize>(&self, at: usize) -> Result<[u8; N], ParseError> {
        match self.0.get(at..at + N) {
            Some(b) => Ok(b.try_into().unwrap()),
            None => bad("MP4: a box cut short"),
        }
    }
    fn u8(&self, at: usize) -> Result<u8, ParseError> {
        Ok(self.get::<1>(at)?[0])
    }
    fn u16(&self, at: usize) -> Result<u16, ParseError> {
        Ok(u16::from_be_bytes(self.get(at)?))
    }
    fn u32(&self, at: usize) -> Result<u32, ParseError> {
        Ok(u32::from_be_bytes(self.get(at)?))
    }
    fn i32(&self, at: usize) -> Result<i32, ParseError> {
        Ok(i32::from_be_bytes(self.get(at)?))
    }
    fn u64(&self, at: usize) -> Result<u64, ParseError> {
        Ok(u64::from_be_bytes(self.get(at)?))
    }
}

fn moov(body: &[u8]) -> Result<(Vec<Trak>, Option<i64>), ParseError> {
    let mut scale = 1000u64;
    let mut duration = None;
    let mut traks = Vec::new();
    let mut trex = HashMap::new();
    for (kind, b) in boxes(body)? {
        match &kind {
            b"mvhd" => {
                let r = R(b);
                let (s, d) = if r.u8(0)? == 1 { (r.u32(20)?, r.u64(24)?) } else { (r.u32(12)?, r.u32(16)? as u64) };
                scale = s.max(1) as u64;
                if d != 0 && d != u32::MAX as u64 && d != u64::MAX {
                    duration = Some(d);
                }
            },
            b"trak" => {
                if let Some(t) = trak(b)? {
                    traks.push(t);
                }
            },
            b"mvex" => {
                for (kind, b) in boxes(b)? {
                    match &kind {
                        b"trex" => {
                            let r = R(b);
                            trex.insert(
                                r.u32(4)? as u64,
                                Defaults { duration: r.u32(12)?, size: r.u32(16)?, flags: r.u32(20)? },
                            );
                        },
                        b"mehd" => {
                            let r = R(b);
                            let d = if r.u8(0)? == 1 { r.u64(4)? } else { r.u32(4)? as u64 };
                            if d != 0 {
                                duration = Some(d);
                            }
                        },
                        _ => {},
                    }
                }
            },
            _ => {},
        }
    }
    for t in &mut traks {
        if let Some(d) = trex.get(&t.track.id) {
            t.defaults = d.clone();
        }
        let mut shift: i128 = 0;
        for &(length, media) in &t.edits {
            if media == -1 {
                shift += ticks(length as i128, scale) as i128;
            } else {
                shift -= ticks(media as i128, t.scale) as i128;
                break;
            }
        }
        t.shift = shift.clamp(-(crate::SECOND as i128) * 86_400, crate::SECOND as i128 * 86_400) as crate::Time;
    }
    Ok((traks, duration.map(|d| ticks(d as i128, scale))))
}

fn trak(body: &[u8]) -> Result<Option<Trak>, ParseError> {
    let Some(tkhd) = child(body, b"tkhd")? else { return bad("MP4: a trak without its tkhd") };
    let r = R(tkhd);
    let id = if r.u8(0)? == 1 { r.u32(20)? } else { r.u32(12)? } as u64;
    let mut edits = Vec::new();
    if let Some(elst) = child(body, b"edts")?.map(|e| child(e, b"elst")).transpose()?.flatten() {
        let r = R(elst);
        let v1 = r.u8(0)? == 1;
        let n = (r.u32(4)? as usize).min(elst.len() / 12);
        for i in 0..n {
            edits.push(if v1 {
                (r.u64(8 + i * 20)?, r.u64(16 + i * 20)? as i64)
            } else {
                (r.u32(8 + i * 12)? as u64, r.i32(12 + i * 12)? as i64)
            });
        }
    }
    let Some(mdia) = child(body, b"mdia")? else { return bad("MP4: a trak without its mdia") };
    let Some(mdhd) = child(mdia, b"mdhd")? else { return bad("MP4: an mdia without its mdhd") };
    let r = R(mdhd);
    let (scale, lang) = if r.u8(0)? == 1 { (r.u32(20)?, r.u16(32)?) } else { (r.u32(12)?, r.u16(20)?) };
    let Some(hdlr) = child(mdia, b"hdlr")? else { return bad("MP4: an mdia without its hdlr") };
    let kind = match &R(hdlr).get::<4>(8)? {
        b"vide" => Kind::Video,
        b"soun" => Kind::Audio,
        b"text" | b"subt" | b"sbtl" => Kind::Text,
        _ => return Ok(None),
    };
    let stsd = child(mdia, b"minf")?
        .map(|m| child(m, b"stbl"))
        .transpose()?
        .flatten()
        .map(|s| child(s, b"stsd"))
        .transpose()?
        .flatten();
    let Some(stsd) = stsd else { return bad("MP4: a trak without its stsd") };
    let entries = boxes(stsd.get(8..).unwrap_or(&[]))?;
    let Some((format, entry)) = entries.first() else { return bad("MP4: an stsd without an entry") };
    let mut t = Track::new(id, kind, Codec::Other(String::from_utf8_lossy(format).into_owned()));
    t.language = language(lang);
    match kind {
        Kind::Video => {
            let r = R(entry);
            t.width = r.u16(24)? as u32;
            t.height = r.u16(26)? as u32;
            let inner = entry.get(78..).unwrap_or(&[]);
            let (codec, config): (Codec, &[u8; 4]) = match format {
                b"avc1" | b"avc3" => (Codec::H264, b"avcC"),
                b"hvc1" | b"hev1" => (Codec::H265, b"hvcC"),
                b"vp09" => (Codec::Vp9, b"vpcC"),
                b"vp08" => (Codec::Vp8, b"vpcC"),
                b"av01" => (Codec::Av1, b"av1C"),
                b"encv" => return bad("MP4: encrypted tracks are not played"),
                _ => return Ok(Some(Trak { track: t, scale: scale.max(1) as u64, defaults: Defaults::default(), next: 0, edits: edits.clone(), shift: 0 })),
            };
            t.codec = codec;
            if let Some(c) = child(inner, config)? {
                t.private = c.to_vec();
            }
        },
        Kind::Audio => {
            let r = R(entry);
            let version = r.u16(8)?;
            t.channels = r.u16(16)? as u32;
            t.rate = r.u32(24)? >> 16;
            let skip = match version {
                1 => 16,
                2 => 36,
                _ => 0,
            };
            let inner = entry.get(28 + skip..).unwrap_or(&[]);
            match format {
                b"mp4a" => {
                    let Some(esds) = child(inner, b"esds")? else { return bad("MP4: an mp4a without its esds") };
                    let (object, config) = esds_config(esds.get(4..).unwrap_or(&[]))?;
                    t.codec = match object {
                        0x69 | 0x6B => Codec::Mp3,
                        _ => Codec::Aac,
                    };
                    t.private = config;
                },
                b"Opus" => {
                    t.codec = Codec::Opus;
                    if let Some(d) = child(inner, b"dOps")? {
                        t.private = opus_head(d)?;
                    }
                },
                b"fLaC" => {
                    t.codec = Codec::Flac;
                    if let Some(d) = child(inner, b"dfLa")? {
                        t.private = d.get(4..).unwrap_or(&[]).to_vec();
                    }
                },
                b"enca" => return bad("MP4: encrypted tracks are not played"),
                _ => {},
            }
        },
        Kind::Text => {},
    }
    Ok(Some(Trak { track: t, scale: scale.max(1) as u64, defaults: Defaults::default(), next: 0, edits: edits.clone(), shift: 0 }))
}

/// ISO 639-2/T packed in 15 bits (three letters of 5 bits, 0x60 added).
fn language(code: u16) -> String {
    let l = [(code >> 10) & 31, (code >> 5) & 31, code & 31];
    if l.iter().any(|&c| c == 0) {
        return String::new();
    }
    let s: String = l.iter().map(|&c| (c as u8 + 0x60) as char).collect();
    if s == "und" { String::new() } else { s }
}

/// The ES_Descriptor (14496-1 7.2.6.5): the object type and the DecoderSpecificInfo.
fn esds_config(b: &[u8]) -> Result<(u8, Vec<u8>), ParseError> {
    fn descriptor(b: &[u8]) -> Result<(u8, &[u8], &[u8]), ParseError> {
        let Some((&tag, mut rest)) = b.split_first() else { return bad("MP4: an esds cut short") };
        let mut size = 0usize;
        for _ in 0..4 {
            let Some((&x, r)) = rest.split_first() else { return bad("MP4: an esds cut short") };
            rest = r;
            size = size << 7 | (x & 0x7F) as usize;
            if x & 0x80 == 0 {
                break;
            }
        }
        if size > rest.len() {
            return bad("MP4: an esds descriptor longer than its box");
        }
        Ok((tag, &rest[..size], &rest[size..]))
    }
    let (tag, es, _) = descriptor(b)?;
    if tag != 3 {
        return bad("MP4: an esds without its ES_Descriptor");
    }
    let r = R(es);
    let flags = r.u8(2)?;
    let mut at = 3;
    if flags & 0x80 != 0 {
        at += 2;
    }
    if flags & 0x40 != 0 {
        at += 1 + r.u8(at)? as usize;
    }
    if flags & 0x20 != 0 {
        at += 2;
    }
    let (tag, config, _) = descriptor(es.get(at..).unwrap_or(&[]))?;
    if tag != 4 {
        return bad("MP4: an esds without its DecoderConfigDescriptor");
    }
    let object = R(config).u8(0)?;
    let specific = match config.get(13..) {
        Some(rest) if !rest.is_empty() => {
            let (tag, info, _) = descriptor(rest)?;
            if tag == 5 { info.to_vec() } else { Vec::new() }
        },
        _ => Vec::new(),
    };
    Ok((object, specific))
}

/// The Opus in ISOBMFF `dOps` box (big-endian) as the OpusHead of RFC 7845 (little-endian),
/// which Opus decoders take.
fn opus_head(d: &[u8]) -> Result<Vec<u8>, ParseError> {
    let r = R(d);
    let channels = r.u8(1)?;
    let mut h = b"OpusHead".to_vec();
    h.push(1);
    h.push(channels);
    h.extend(r.u16(2)?.to_le_bytes());
    h.extend(r.u32(4)?.to_le_bytes());
    h.extend((r.u16(8)? as i16).to_le_bytes());
    let family = r.u8(10)?;
    h.push(family);
    if family != 0 {
        h.extend_from_slice(d.get(11..13 + channels as usize).unwrap_or(&[]));
    }
    Ok(h)
}

/// Writes fragmented MP4 for the tests, box by box.
#[cfg(test)]
pub(crate) mod write {
    pub fn b(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    pub fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
        let mut v = vec![version];
        v.extend(&flags.to_be_bytes()[1..]);
        v.extend_from_slice(body);
        b(kind, &v)
    }

    fn trak(id: u32, scale: u32, handler: &[u8; 4], entry: Vec<u8>) -> Vec<u8> {
        let mut tkhd = vec![0u8; 8];
        tkhd.extend(id.to_be_bytes());
        tkhd.extend([0u8; 72]);
        let mut mdhd = vec![0u8; 8];
        mdhd.extend(scale.to_be_bytes());
        mdhd.extend(0u32.to_be_bytes());
        mdhd.extend(0x15C7u16.to_be_bytes()); // "eng"
        mdhd.extend([0, 0]);
        let mut hdlr = vec![0u8; 4];
        hdlr.extend_from_slice(handler);
        hdlr.extend([0u8; 13]);
        let mut stsd = 1u32.to_be_bytes().to_vec();
        stsd.extend(entry);
        b(
            b"trak",
            &[
                full(b"tkhd", 0, 3, &tkhd),
                b(
                    b"mdia",
                    &[
                        full(b"mdhd", 0, 0, &mdhd),
                        full(b"hdlr", 0, 0, &hdlr),
                        b(b"minf", &b(b"stbl", &full(b"stsd", 0, 0, &stsd))),
                    ]
                    .concat(),
                ),
            ]
            .concat(),
        )
    }

    /// ftyp + moov: H.264 track 1 at 90 kHz (640x360), AAC track 2 at 48 kHz.
    pub fn init() -> Vec<u8> {
        let mut avc1 = vec![0u8; 24];
        avc1.extend(640u16.to_be_bytes());
        avc1.extend(360u16.to_be_bytes());
        avc1.extend([0u8; 50]);
        avc1.extend(b(b"avcC", &[1, 0x4d, 0x40, 0x1e, 0xff, 0xe0, 0]));
        let mut mp4a = vec![0u8; 16];
        mp4a.extend(2u16.to_be_bytes());
        mp4a.extend(16u16.to_be_bytes());
        mp4a.extend([0u8; 4]);
        mp4a.extend((48000u32 << 16).to_be_bytes());
        // ES_Descriptor(3) > DecoderConfigDescriptor(4) (AAC 0x40) > DecoderSpecificInfo(5)
        let dsi = [5u8, 2, 0x11, 0x90];
        let mut dcd = vec![4u8, 13 + dsi.len() as u8, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        dcd.extend(dsi);
        let mut es = vec![3u8, (3 + dcd.len()) as u8, 0, 1, 0];
        es.extend(dcd);
        mp4a.extend(full(b"esds", 0, 0, &es));
        let mut mvhd = vec![0u8; 8];
        mvhd.extend(1000u32.to_be_bytes());
        mvhd.extend(0u32.to_be_bytes());
        mvhd.extend([0u8; 80]);
        let trex = |id: u32| {
            let mut v = id.to_be_bytes().to_vec();
            v.extend(1u32.to_be_bytes());
            v.extend([0u8; 12]);
            full(b"trex", 0, 0, &v)
        };
        [
            b(b"ftyp", b"iso6\0\0\0\0iso6mp41"),
            b(
                b"moov",
                &[
                    full(b"mvhd", 0, 0, &mvhd),
                    trak(1, 90000, b"vide", b(b"avc1", &avc1)),
                    trak(2, 48000, b"soun", b(b"mp4a", &mp4a)),
                    b(b"mvex", &[trex(1), trex(2)].concat()),
                ]
                .concat(),
            ),
        ]
        .concat()
    }

    /// moof + mdat: `n` video frames of 3000 ticks from `start` (the first a key frame, with
    /// composition offsets of 3000 as B-frames make), and `n` AAC frames of 1024 at 48 kHz.
    pub fn fragment(start_s: u32, n: u32) -> Vec<u8> {
        let traf = |id: u32, dts: u64, dur: u32, size: u32, video: bool, off: i32| {
            let tfhd = full(b"tfhd", 0, 0x20000, &id.to_be_bytes());
            let tfdt = full(b"tfdt", 1, 0, &dts.to_be_bytes());
            let mut trun = n.to_be_bytes().to_vec();
            trun.extend(off.to_be_bytes());
            for i in 0..n {
                trun.extend(dur.to_be_bytes());
                trun.extend(size.to_be_bytes());
                let flags: u32 = if !video || i == 0 { 0x0200_0000 } else { 0x0101_0000 };
                trun.extend(flags.to_be_bytes());
                trun.extend(if video { 3000u32 } else { 0 }.to_be_bytes());
            }
            b(b"traf", &[tfhd, tfdt, full(b"trun", 0, 0xF01, &trun)].concat())
        };
        let make = |voff: i32, aoff: i32| {
            b(
                b"moof",
                &[
                    full(b"mfhd", 0, 0, &1u32.to_be_bytes()),
                    traf(1, start_s as u64 * 90000, 3000, 50, true, voff),
                    traf(2, start_s as u64 * 48000, 1024, 10, false, aoff),
                ]
                .concat(),
            )
        };
        let size = make(0, 0).len() as i32;
        let moof = make(size + 8, size + 8 + 50 * n as i32);
        let mut data = vec![0xAAu8; 50 * n as usize];
        data.extend(vec![0xBBu8; 10 * n as usize]);
        [moof, b(b"mdat", &data)].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::write::*;
    use super::*;

    #[test]
    fn init_and_fragments_give_tracks_and_frames() {
        let stream = [b(b"styp", b"msdh"), init(), fragment(0, 30), b(b"sidx", &[0; 30]), fragment(1, 30)].concat();
        for piece in [stream.len(), 333, 1] {
            let mut r = Reader::default();
            let mut inits = Vec::new();
            let mut frames = Vec::new();
            for c in stream.chunks(piece) {
                for s in r.push(c).unwrap() {
                    match s {
                        Segment::Init(i) => inits.push(i),
                        Segment::Frames(f) => frames.extend(f),
                    }
                }
            }
            assert_eq!(inits.len(), 1);
            let t = &inits[0].tracks;
            assert_eq!((t[0].kind, t[0].codec.clone(), t[0].width, t[0].height), (Kind::Video, Codec::H264, 640, 360));
            assert_eq!(t[0].private, vec![1, 0x4d, 0x40, 0x1e, 0xff, 0xe0, 0]);
            assert_eq!(t[0].language, "eng");
            assert_eq!((t[1].codec.clone(), t[1].rate, t[1].channels), (Codec::Aac, 48000, 2));
            assert_eq!(t[1].private, vec![0x11, 0x90]);
            let v: Vec<&Frame> = frames.iter().filter(|f| f.track == 1).collect();
            let a: Vec<&Frame> = frames.iter().filter(|f| f.track == 2).collect();
            assert_eq!((v.len(), a.len()), (60, 60));
            assert!(v[0].key && !v[1].key && v[30].key);
            assert_eq!(v[1].dts, 33_333_333);
            assert_eq!(v[1].pts, 66_666_667);
            assert_eq!(v[30].dts, 1_000_000_000);
            assert_eq!(a[1].pts, 21_333_333);
            assert_eq!(a[1].duration, 21_333_334, "lengths so that frames touch");
            assert_eq!(a[0].end(), a[1].pts);
            assert!(v.iter().all(|f| f.data.len() == 50 && f.data[0] == 0xAA));
            assert!(a.iter().all(|f| f.data.len() == 10 && f.data[0] == 0xBB));
            assert!(!r.in_media_segment());
            assert_eq!(r.kept(), 0);
        }
    }

    #[test]
    fn a_moof_waits_for_its_mdat() {
        let mut r = Reader::default();
        r.push(&init()).unwrap();
        let f = fragment(0, 10);
        assert!(r.push(&f[..f.len() - 1]).unwrap().is_empty());
        assert!(r.in_media_segment());
        let out = r.push(&f[f.len() - 1..]).unwrap();
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn broken_bytes_end_with_an_error_never_a_panic() {
        let good = [init(), fragment(0, 10)].concat();
        let mut seed = 99u64;
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..3 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let i = (seed >> 33) as usize % b.len();
                b[i] = (seed >> 13) as u8;
            }
            let mut r = Reader::default();
            let _ = r.push(&b);
        }
    }

    #[test]
    fn dops_becomes_an_opus_head() {
        let dops = [0u8, 2, 0x01, 0x38, 0, 0, 0xBB, 0x80, 0, 0, 0];
        let h = opus_head(&dops).unwrap();
        assert_eq!(&h[..8], b"OpusHead");
        assert_eq!(h[9], 2);
        assert_eq!(u16::from_le_bytes([h[10], h[11]]), 312);
        assert_eq!(u32::from_le_bytes([h[12], h[13], h[14], h[15]]), 48000);
        assert_eq!(h.len(), 19);
    }
}

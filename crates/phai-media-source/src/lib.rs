//! Media Source Extensions (W3C, https://w3c.github.io/media-source/) for Phai Browser's Servo:
//! what a `SourceBuffer` does with the bytes a page appends, apart from the DOM and from the
//! player, so it is tested here on its own (docs/mse.md, steps ม1-ม4).
//!
//! - [`webm`] and [`mp4`]: the byte stream formats of the MSE registry (WebM, ISO BMFF), read
//!   from their specifications: initialization segments give the tracks, media segments give
//!   the coded frames with their times.
//! - [`buffer`]: a SourceBuffer's track buffers and the spec's coded frame processing, removal,
//!   eviction and buffered ranges.
//!
//! Times are whole nanoseconds ([`Time`]), as the spec's doubles rounded once: frames that touch
//! in the stream touch here too.

pub mod buffer;
pub mod mp4;
pub mod webm;

use std::sync::Arc;

/// A time in nanoseconds.
pub type Time = i64;

pub const SECOND: Time = 1_000_000_000;

/// Seconds (the DOM's doubles) to [`Time`].
pub fn time(seconds: f64) -> Time {
    if seconds.is_nan() {
        0
    } else if seconds >= (i64::MAX / SECOND) as f64 {
        Time::MAX
    } else if seconds <= (i64::MIN / SECOND) as f64 {
        Time::MIN
    } else {
        (seconds * SECOND as f64).round() as Time
    }
}

/// [`Time`] to seconds.
pub fn seconds(t: Time) -> f64 {
    t as f64 / SECOND as f64
}

/// `ticks / scale` seconds, in nanoseconds, rounded to the nearest.
pub fn ticks(ticks: i128, scale: u64) -> Time {
    if scale == 0 {
        return 0;
    }
    let n = ticks * SECOND as i128;
    let s = scale as i128;
    let q = if n >= 0 { (n + s / 2) / s } else { (n - s / 2) / s };
    q.clamp(i64::MIN as i128, i64::MAX as i128) as Time
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Video,
    Text,
}

/// The codecs a track may carry (what a player needs to choose a decoder).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Codec {
    Vp8,
    Vp9,
    Av1,
    H264,
    H265,
    Opus,
    Vorbis,
    Aac,
    Mp3,
    Flac,
    /// A codec this reader does not know, by the name the stream gives it.
    Other(String),
}

impl Codec {
    pub fn name(&self) -> &str {
        match self {
            Codec::Vp8 => "vp8",
            Codec::Vp9 => "vp9",
            Codec::Av1 => "av1",
            Codec::H264 => "h264",
            Codec::H265 => "h265",
            Codec::Opus => "opus",
            Codec::Vorbis => "vorbis",
            Codec::Aac => "aac",
            Codec::Mp3 => "mp3",
            Codec::Flac => "flac",
            Codec::Other(s) => s,
        }
    }
}

/// A track of an initialization segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// The track's number in the stream (WebM TrackNumber, MP4 track_ID).
    pub id: u64,
    pub kind: Kind,
    pub codec: Codec,
    /// What the decoder needs before the first frame, as the container keeps it: WebM's
    /// CodecPrivate; MP4's avcC, hvcC, vpcC, av1C, AudioSpecificConfig; Opus as an OpusHead.
    pub private: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub rate: u32,
    pub channels: u32,
    pub language: String,
    pub label: String,
    /// Frames' usual length, when the stream says it.
    pub default_duration: Option<Time>,
}

impl Track {
    pub fn new(id: u64, kind: Kind, codec: Codec) -> Track {
        Track {
            id,
            kind,
            codec,
            private: Vec::new(),
            width: 0,
            height: 0,
            rate: 0,
            channels: 0,
            language: String::new(),
            label: String::new(),
            default_duration: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InitSegment {
    pub tracks: Vec<Track>,
    /// The stream's own duration, when it gives one.
    pub duration: Option<Time>,
}

/// A coded frame: one access unit of one track.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub track: u64,
    pub pts: Time,
    pub dts: Time,
    pub duration: Time,
    pub key: bool,
    pub data: Arc<[u8]>,
}

impl Frame {
    pub fn end(&self) -> Time {
        self.pts.saturating_add(self.duration)
    }
}

/// What a byte stream reader found in the bytes given to it.
#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Init(InitSegment),
    Frames(Vec<Frame>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) fn bad<T>(why: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError(why.into()))
}

/// A byte stream format of the MSE registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    WebM,
    Mp4,
}

/// The type a page gives to `addSourceBuffer`, `changeType` and `isTypeSupported`, read as
/// RFC 6838 / 6381 and the MSE byte stream format registry: the format and the codecs it names
/// (lowercased), or None when it is not one this reader takes. The registry's WebM and ISO BMFF
/// formats need a `codecs` parameter naming at least one codec, every codec well formed and one
/// that format carries, and an `audio/` type names audio codecs only.
pub fn parse_type(mime: &str) -> Option<(Format, Kind, Vec<String>)> {
    let mut parts = mime.split(';');
    let essence = parts.next()?.trim().to_ascii_lowercase();
    let (format, kind) = match essence.as_str() {
        "video/webm" => (Format::WebM, Kind::Video),
        "audio/webm" => (Format::WebM, Kind::Audio),
        "video/mp4" => (Format::Mp4, Kind::Video),
        "audio/mp4" => (Format::Mp4, Kind::Audio),
        _ => return None,
    };
    let mut codecs: Option<Vec<String>> = None;
    for p in parts {
        let Some((k, v)) = p.split_once('=') else { continue };
        if !k.trim().eq_ignore_ascii_case("codecs") {
            continue;
        }
        let v = v.trim();
        let v = v.strip_prefix('"').map_or(Some(v), |v| v.strip_suffix('"'))?;
        let list: Vec<String> = v.split(',').map(|c| c.trim().to_ascii_lowercase()).collect();
        if list.iter().any(|c| c.is_empty()) {
            return None;
        }
        codecs = Some(list);
    }
    let codecs = codecs?;
    for c in &codecs {
        let codec = codec_of(c)?;
        if !carried(format, c, &codec) {
            return None;
        }
        if kind == Kind::Audio && codec_kind(&codec) != Kind::Audio {
            return None;
        }
    }
    Some((format, kind, codecs))
}

fn codec_kind(c: &Codec) -> Kind {
    match c {
        Codec::Vp8 | Codec::Vp9 | Codec::Av1 | Codec::H264 | Codec::H265 => Kind::Video,
        _ => Kind::Audio,
    }
}

/// Whether a byte stream format carries a codec (the WebM and ISO BMFF registry entries).
fn carried(format: Format, name: &str, c: &Codec) -> bool {
    match format {
        Format::WebM => matches!(c, Codec::Vp8 | Codec::Vp9 | Codec::Av1 | Codec::Opus | Codec::Vorbis),
        Format::Mp4 => match c {
            Codec::Vp9 => name.starts_with("vp09"),
            Codec::H264 | Codec::H265 | Codec::Av1 | Codec::Aac | Codec::Mp3 | Codec::Opus | Codec::Flac => true,
            _ => false,
        },
    }
}

fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// The codec an RFC 6381 codecs string names (`vp09.00.10.08`, `avc1.4d401e`, `opus`...).
pub fn codec_of(name: &str) -> Option<Codec> {
    let n = name.to_ascii_lowercase();
    let parts: Vec<&str> = n.split('.').collect();
    Some(match parts[..] {
        ["vp8"] | ["vp8", "0"] => Codec::Vp8,
        ["vp9"] | ["vp9", "0"] => Codec::Vp9,
        // vp09.PP.LL.DD[.CC.cp.tc.mc.FF] (VP9's codecs parameter string)
        ["vp09", ref rest @ ..] if rest.len() >= 3 && rest.iter().all(|p| digits(p)) => Codec::Vp9,
        // av01.P.LLT.DD[...]
        ["av01", p, l, d, ..] if digits(p) && l.len() == 3 && digits(&l[..2]) && digits(d) => Codec::Av1,
        ["avc1" | "avc3", p] if hex(p, 6) => Codec::H264,
        ["hev1" | "hvc1", _, ..] => Codec::H265,
        ["opus"] => Codec::Opus,
        ["vorbis"] => Codec::Vorbis,
        ["flac"] => Codec::Flac,
        ["mp3"] => Codec::Mp3,
        // mp4a.40.N (MPEG-4 audio object types), mp4a.66/.67/.68 (MPEG-2 AAC), mp4a.69/.6b (MP3)
        ["mp4a", "40", "34"] => Codec::Mp3,
        ["mp4a", "40", t] if digits(t) && t.len() <= 2 && t != "0" => Codec::Aac,
        ["mp4a", "66" | "67" | "68"] => Codec::Aac,
        ["mp4a", "69" | "6b"] => Codec::Mp3,
        _ => return None,
    })
}

/// A reader of a byte stream: bytes in (in pieces of any size), segments out.
pub enum Reader {
    WebM(webm::Reader),
    Mp4(mp4::Reader),
}

impl Reader {
    pub fn new(format: Format) -> Reader {
        match format {
            Format::WebM => Reader::WebM(webm::Reader::default()),
            Format::Mp4 => Reader::Mp4(mp4::Reader::default()),
        }
    }

    /// Reads what it can of `data` after what came before; keeps the rest for the next call.
    pub fn push(&mut self, data: &[u8]) -> Result<Vec<Segment>, ParseError> {
        match self {
            Reader::WebM(r) => r.push(data),
            Reader::Mp4(r) => r.push(data),
        }
    }

    /// The spec's "reset parser state": forgets bytes kept, back to waiting for a segment.
    pub fn reset(&mut self) {
        match self {
            Reader::WebM(r) => r.reset(),
            Reader::Mp4(r) => r.reset(),
        }
    }

    /// Whether it is inside a media segment (the spec's PARSING_MEDIA_SEGMENT).
    pub fn in_media_segment(&self) -> bool {
        match self {
            Reader::WebM(r) => r.in_media_segment(),
            Reader::Mp4(r) => r.in_media_segment(),
        }
    }

    /// Bytes kept waiting for the rest of an element or box.
    pub fn kept(&self) -> usize {
        match self {
            Reader::WebM(r) => r.kept(),
            Reader::Mp4(r) => r.kept(),
        }
    }
}

/// Bytes kept between pushes: read from the front, added at the back, without moving the whole
/// of it at each read (a page may append a megabyte a few bytes at a time).
#[derive(Default)]
pub(crate) struct Bytes {
    data: Vec<u8>,
    at: usize,
}

impl Bytes {
    pub fn add(&mut self, more: &[u8]) {
        if self.at > 0 && self.at * 2 >= self.data.len() {
            self.data.drain(..self.at);
            self.at = 0;
        }
        self.data.extend_from_slice(more);
    }

    pub fn get(&self) -> &[u8] {
        &self.data[self.at..]
    }

    pub fn eat(&mut self, n: usize) {
        self.at = (self.at + n).min(self.data.len());
        if self.at == self.data.len() {
            self.data.clear();
            self.at = 0;
        }
    }

    pub fn clear(&mut self) {
        self.data.clear();
        self.at = 0;
    }

    pub fn len(&self) -> usize {
        self.data.len() - self.at
    }
}


#[cfg(test)]
mod type_tests {
    use super::*;

    #[test]
    fn types_as_the_registry_says() {
        // WPT media-source/mediasource-is-type-supported.html's lists
        for t in ["video", "video/", "video/webm", "video/webm;", "video/webm;codecs", "video/webm;codecs=",
            "video/webm;codecs=\"", "video/webm;codecs=\"\"", "video/webm;codecs=\",\"",
            "audio/webm;aaacodecsbbb=opus", "unsupported_mediatype", "", "xxx", "text/html", "image/jpeg",
            "audio/webm;codecs=\"vp8\"", "audio/mp4;codecs=\"avc1.4d001e\"", "audio/mp4;codecs=\"vorbis\"",
            "audio/webm;codecs=\"mp4a.40.2\"", "video/mp4;codecs=\"vp8\"", "video/mp4;codecs=\"vorbis\"",
            "video/webm;codecs=\"mp4a.40.2\"", "audio/mpeg;codecs=\"mp3\"", "audio/aac;codecs=\"aac\"",
            "audio/mp4;codecs=\"mp4a\"", "audio/mp4;codecs=\"mp4a.40\"", "audio/mp4;codecs=\"mp4a.40.\"",
            "audio/mp4;codecs=\"mp4a.67.3\""] {
            assert!(parse_type(t).is_none(), "{t}");
        }
        for t in ["video/webm;codecs=\"vp8\"", "video/webm;codecs=\"vorbis\"", "video/webm;codecs=\"vp8,vorbis\"",
            "video/webm;codecs=\"vorbis, vp8\"", "AUDIO/WEBM;CODECS=\"vorbis\"", "audio/webm;codecs=vorbis;test=\"6\"",
            "audio/webm;codecs=\"opus\"", "video/webm;codecs=\"opus\"", "video/mp4;codecs=\"avc1.4d001e\"",
            "audio/mp4;codecs=\"mp4a.40.2\"", "audio/mp4;codecs=\"mp4a.40.5\"", "audio/mp4;codecs=\"mp4a.67\"",
            "video/mp4;codecs=\"mp4a.40.2 , avc1.4d001e \"", "audio/mp4;codecs=\"Opus\"", "video/mp4;codecs=\"fLaC\"",
            "video/webm; codecs=\"vp09.00.10.08\"", "video/mp4; codecs=\"av01.0.05M.08\""] {
            assert!(parse_type(t).is_some(), "{t}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_and_codecs_are_read() {
        let (f, k, c) = parse_type("video/webm; codecs=\"vp9, opus\"").unwrap();
        assert_eq!((f, k), (Format::WebM, Kind::Video));
        assert_eq!(c, vec!["vp9", "opus"]);
        let (f, _, c) = parse_type("Video/MP4;codecs=\"avc1.4d401f,mp4a.40.2\"").unwrap();
        assert_eq!(f, Format::Mp4);
        assert_eq!(codec_of(&c[0]), Some(Codec::H264));
        assert_eq!(codec_of(&c[1]), Some(Codec::Aac));
        assert_eq!(codec_of("vp09.00.51.08.01.01.01.01.00"), Some(Codec::Vp9));
        assert_eq!(codec_of("av01.0.05M.08"), Some(Codec::Av1));
        assert!(parse_type("video/x-flv").is_none());
        assert!(parse_type("video/webm").is_none(), "the registry wants a codecs parameter");
    }

    #[test]
    fn ticks_round_to_the_nearest_nanosecond() {
        assert_eq!(ticks(1024, 48000), 21_333_333);
        assert_eq!(ticks(2048, 48000), 42_666_667);
        assert_eq!(ticks(-1, 3), -333_333_333);
        assert_eq!(time(1.5), 1_500_000_000);
        assert_eq!(time(f64::INFINITY), Time::MAX);
    }

    #[test]
    fn kept_bytes_do_not_move_at_every_read() {
        let mut b = Bytes::default();
        for i in 0..100_000u32 {
            b.add(&[i as u8]);
            if i % 3 == 0 {
                b.eat(1);
            }
        }
        assert_eq!(b.len(), 100_000 - 33_334);
        assert!(b.data.capacity() < 400_000);
    }
}

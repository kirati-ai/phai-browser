//! Files made by GStreamer's muxers (webmmux, isofmp4mux) on this machine (tests/mse), read
//! as a page appends them: in pieces of any size.

use phai_media_source::buffer::Buffer;
use phai_media_source::{seconds, Codec, Format, Kind};

fn file(name: &str) -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/mse").join(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn check(name: &str, format: Format, video: Codec, audio: Codec) {
    let bytes = file(name);
    for piece in [bytes.len(), 65536, 1000, 17] {
        let mut b = Buffer::new(format, Kind::Video);
        let mut inits = 0;
        for c in bytes.chunks(piece) {
            inits += b.append(c).unwrap().inits.len();
        }
        assert_eq!(inits, 1);
        let v = b.tracks.iter().find(|t| t.track.kind == Kind::Video).unwrap();
        let a = b.tracks.iter().find(|t| t.track.kind == Kind::Audio).unwrap();
        assert_eq!(v.track.codec, video);
        assert_eq!(a.track.codec, audio);
        assert_eq!((v.track.width, v.track.height), (640, 360));
        assert_eq!(a.track.channels, 2);
        assert!(!v.track.private.is_empty() || video == Codec::Vp9, "{name}: the video's decoder setup");
        assert!(!a.track.private.is_empty(), "{name}: the audio's decoder setup");
        assert!((295..=300).contains(&v.len()), "{name}: {} video frames", v.len());
        let r = b.buffered(false);
        assert_eq!(r.len(), 1, "{name} in pieces of {piece}: {r:?}");
        let (s, e) = (seconds(r[0].0), seconds(r[0].1));
        assert!(s < 0.1 && e > 9.8, "{name}: {s}..{e}");
    }
}

#[test]
fn webm_from_webmmux() {
    check("test-vp9-opus.webm", Format::WebM, Codec::Vp9, Codec::Opus);
}

#[test]
fn fragmented_mp4_from_isofmp4mux() {
    check("test-h264-aac.mp4", Format::Mp4, Codec::H264, Codec::Aac);
}

/// WPT media-source's own test files (servo/tests/wpt, there when Servo's source is), broken as
/// mediasource-errors.html breaks them: a media segment written into the middle of another.
#[test]
fn wpt_broken_streams_are_errors() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../servo/tests/wpt/tests/media-source");
    for (name, format, init, media) in [("mp4/test.mp4", Format::Mp4, 1413usize, 24034usize), ("webm/test.webm", Format::WebM, 4116, 26583)] {
        let Ok(mut bytes) = std::fs::read(root.join(name)) else { return };
        // a media segment before the initialization segment
        let mut b = Buffer::new(format, Kind::Video);
        assert!(b.append(&bytes[init..init + media]).is_err(), "{name}: media first");
        // the whole file plays
        let mut b = Buffer::new(format, Kind::Video);
        assert!(b.append(&bytes).is_ok(), "{name}: whole");
        // a media segment over the middle of the first one
        let seg = bytes[init..init + media].to_vec();
        let at = init + (media - 1) / 2;
        bytes[at..at + seg.len()].copy_from_slice(&seg);
        let mut b = Buffer::new(format, Kind::Video);
        assert!(b.append(&bytes).is_err(), "{name}: broken");
    }
}

/// WPT's invalid-codec files: a track of a codec no one knows ('zzzz', V_ZZZ) is an append error.
#[test]
fn wpt_unknown_codecs_are_errors() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../servo/tests/wpt/tests/media-source");
    for (name, format) in [("mp4/invalid-codec.mp4", Format::Mp4), ("webm/invalid-codec.webm", Format::WebM)] {
        let Ok(bytes) = std::fs::read(root.join(name)) else { return };
        assert!(Buffer::new(format, Kind::Video).append(&bytes).is_err(), "{name}");
    }
}

/// WPT's test.mp4: the video's edit list starts with an empty edit of 95 ms, so its frames
/// start at 0.095 s and the buffered ranges (both tracks) at 0.095 s, as Chrome gives them.
#[test]
fn wpt_edit_list_moves_the_video() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../servo/tests/wpt/tests/media-source");
    let Ok(bytes) = std::fs::read(root.join("mp4/test.mp4")) else { return };
    let mut b = Buffer::new(Format::Mp4, Kind::Video);
    b.append(&bytes).unwrap();
    let v = b.tracks.iter().find(|t| t.track.kind == Kind::Video).unwrap();
    assert_eq!(v.ranges()[0].0, 95_000_000);
    let a = b.tracks.iter().find(|t| t.track.kind == Kind::Audio).unwrap();
    assert_eq!(a.ranges()[0].0, 0);
    assert_eq!(b.buffered(false)[0].0, 95_000_000);
}

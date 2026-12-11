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

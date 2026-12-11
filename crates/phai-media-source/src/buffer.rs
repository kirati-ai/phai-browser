//! A SourceBuffer's track buffers and the algorithms of the MSE specification that work on
//! them: the segment parser loop's results, the initialization segment received algorithm's
//! checks (3.5.7), coded frame processing (3.5.8), coded frame removal (3.5.9), coded frame
//! eviction (3.5.11), and the buffered ranges (3.3 `buffered`).
//!
//! Frames are kept in decode order in a B-tree, so frames appended into the middle (a page that
//! seeks back and fills in) cost a logarithm, not a move of all the rest.

use std::collections::BTreeMap;
use std::ops::Bound;

use crate::{Format, Frame, InitSegment, Kind, ParseError, Reader, Segment, Time, Track};

/// Video buffers may hold this much before the oldest frames are let go, as Chrome's.
pub const VIDEO_QUOTA: usize = 150 << 20;
/// Audio-only buffers, as Chrome's.
pub const AUDIO_QUOTA: usize = 12 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Segments,
    Sequence,
}

/// A frame's place in its track buffer: decode time, then the order it came in.
pub type Place = (Time, u64);

pub struct TrackBuffer {
    pub track: Track,
    frames: BTreeMap<Place, Frame>,
    next: u64,
    last_dts: Option<Time>,
    last_duration: Option<Time>,
    highest_end: Option<Time>,
    need_key: bool,
    /// How far a presentation time may be after its decode time, and before it.
    pts_after: Time,
    pts_before: Time,
    bytes: usize,
    ranges: Vec<(Time, Time)>,
    /// The longest frame yet.
    longest: Time,
}

impl TrackBuffer {
    fn new(track: Track) -> TrackBuffer {
        TrackBuffer {
            track,
            frames: BTreeMap::new(),
            next: 0,
            last_dts: None,
            last_duration: None,
            highest_end: None,
            need_key: true,
            pts_after: 0,
            pts_before: 0,
            bytes: 0,
            ranges: Vec::new(),
            longest: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The buffered ranges of this track, in presentation time.
    pub fn ranges(&self) -> &[(Time, Time)] {
        &self.ranges
    }

    /// The frames after `after` (all of them when None), in decode order.
    pub fn frames_after(&self, after: Option<Place>) -> impl Iterator<Item = (Place, &Frame)> {
        let from = match after {
            Some(p) => Bound::Excluded(p),
            None => Bound::Unbounded,
        };
        self.frames.range((from, Bound::Unbounded)).map(|(p, f)| (*p, f))
    }

    /// Where to start playing at `t`: just before the last key frame presented at or before
    /// `t` (so that frame is the next one), or before the first frame after `t` when there is
    /// none before it. None: nothing at or after `t`.
    pub fn start_at(&self, t: Time) -> Option<Option<Place>> {
        if !self.ranges.iter().any(|r| r.1 > t) {
            return None;
        }
        let hi = t.saturating_add(self.pts_before);
        let mut found = None;
        for (p, f) in self.frames.range(..=(hi, u64::MAX)).rev() {
            if f.key && f.pts <= t {
                found = Some(*p);
                break;
            }
        }
        let start = match found {
            Some(p) => p,
            None => {
                let lo = t.saturating_sub(self.pts_after);
                let (p, _) = self
                    .frames
                    .range((lo, 0)..)
                    .find(|(_, f)| f.key && f.end() > t)?;
                *p
            },
        };
        Some(self.frames.range(..start).next_back().map(|(p, _)| *p))
    }

    /// The frames whose presentation time is in [from, to).
    fn presented_in(&self, from: Time, to: Time) -> Vec<Place> {
        if from >= to {
            return Vec::new();
        }
        let lo = from.saturating_sub(self.pts_after);
        let hi = to.saturating_add(self.pts_before);
        self.frames
            .range((lo, 0)..(hi, u64::MAX))
            .filter(|(_, f)| f.pts >= from && f.pts < to)
            .map(|(p, _)| *p)
            .collect()
    }

    /// Takes frames away, then those that may need them to be decoded: the frames after them
    /// up to the next key frame (3.5.8 step 15, 3.5.9 step 3.4).
    fn take(&mut self, places: &[Place]) -> bool {
        let Some(first) = places.iter().min().copied() else {
            return false;
        };
        let mut hull: Option<(Time, Time)> = None;
        let mut gone = |f: Frame, bytes: &mut usize| {
            *bytes -= f.data.len();
            hull = Some(match hull {
                None => (f.pts, f.end()),
                Some((s, e)) => (s.min(f.pts), e.max(f.end())),
            });
        };
        for p in places {
            if let Some(f) = self.frames.remove(p) {
                gone(f, &mut self.bytes);
            }
        }
        let after: Vec<Place> = self
            .frames
            .range((Bound::Excluded(first), Bound::Unbounded))
            .take_while(|(_, f)| !f.key)
            .map(|(p, _)| *p)
            .collect();
        for p in after {
            if let Some(f) = self.frames.remove(&p) {
                gone(f, &mut self.bytes);
            }
        }
        // the ranges without what went, then the frames left there put back
        if let Some((s, e)) = hull {
            cut(&mut self.ranges, s, e);
            let lo = s.saturating_sub(self.longest);
            for place in self.presented_in(lo, e) {
                let f = &self.frames[&place];
                join(&mut self.ranges, f.pts, f.end(), f.duration.max(1));
            }
        }
        true
    }

    fn add(&mut self, f: Frame) {
        self.pts_after = self.pts_after.max(f.pts - f.dts);
        self.pts_before = self.pts_before.max(f.dts - f.pts);
        self.longest = self.longest.max(f.duration);
        join(&mut self.ranges, f.pts, f.end(), f.duration.max(1));
        self.bytes += f.data.len();
        let place = (f.dts, self.next);
        self.next += 1;
        self.frames.insert(place, f);
    }

    fn forget_last(&mut self) {
        self.last_dts = None;
        self.last_duration = None;
        self.highest_end = None;
        self.need_key = true;
    }
}

/// Adds [s, e) to sorted, disjoint ranges, joining those apart by no more than `gap` (a frame
/// missing between them counts as none, as a player plays over it).
fn join(ranges: &mut Vec<(Time, Time)>, s: Time, e: Time, gap: Time) {
    if e <= s {
        return;
    }
    // the common case: at the end
    if let Some(last) = ranges.last_mut() {
        if s >= last.0 && s <= last.1.saturating_add(gap) {
            last.1 = last.1.max(e);
            return;
        }
        if s > last.1 {
            ranges.push((s, e));
            return;
        }
    } else {
        ranges.push((s, e));
        return;
    }
    let i = ranges.partition_point(|r| r.1.saturating_add(gap) < s);
    let mut j = i;
    let (mut ns, mut ne) = (s, e);
    while j < ranges.len() && ranges[j].0 <= ne.saturating_add(gap) {
        ns = ns.min(ranges[j].0);
        ne = ne.max(ranges[j].1);
        j += 1;
    }
    ranges.splice(i..j, [(ns, ne)]);
}

/// Takes [s, e) out of sorted, disjoint ranges.
fn cut(ranges: &mut Vec<(Time, Time)>, s: Time, e: Time) {
    let i = ranges.partition_point(|r| r.1 <= s);
    let mut j = i;
    let mut keep = Vec::new();
    while j < ranges.len() && ranges[j].0 < e {
        let (rs, re) = ranges[j];
        if rs < s {
            keep.push((rs, s));
        }
        if re > e {
            keep.push((e, re));
        }
        j += 1;
    }
    ranges.splice(i..j, keep);
}

/// The intersection of sorted, disjoint range lists.
pub fn intersect(lists: &[&[(Time, Time)]]) -> Vec<(Time, Time)> {
    let Some((first, rest)) = lists.split_first() else {
        return Vec::new();
    };
    let mut out: Vec<(Time, Time)> = first.to_vec();
    for other in rest {
        let mut next = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < out.len() && j < other.len() {
            let s = out[i].0.max(other[j].0);
            let e = out[i].1.min(other[j].1);
            if s < e {
                next.push((s, e));
            }
            if out[i].1 < other[j].1 {
                i += 1;
            } else {
                j += 1;
            }
        }
        out = next;
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppendError {
    /// The bytes are not the format (the spec's append error, a decode error for the element).
    Parse(ParseError),
    /// An initialization segment whose tracks do not match the first one's (3.5.7 step 3.1).
    Tracks(String),
}

/// What an append gave.
#[derive(Debug, Default)]
pub struct Appended {
    /// Initialization segments received, in order, with whether each was the first.
    pub inits: Vec<(InitSegment, bool)>,
    /// Coded frames added (after the append window and the need for a key frame).
    pub added: usize,
}

pub struct Buffer {
    pub mode: Mode,
    /// The spec's timestampOffset.
    pub offset: Time,
    pub window_start: Time,
    /// The spec's appendWindowEnd (Time::MAX for +Infinity).
    pub window_end: Time,
    group_start: Option<Time>,
    group_end: Time,
    pub tracks: Vec<TrackBuffer>,
    first_init: bool,
    reader: Reader,
    pub quota: usize,
}

impl Buffer {
    pub fn new(format: Format, kind: Kind) -> Buffer {
        Buffer {
            mode: Mode::Segments,
            offset: 0,
            window_start: 0,
            window_end: Time::MAX,
            group_start: None,
            group_end: 0,
            tracks: Vec::new(),
            first_init: false,
            reader: Reader::new(format),
            quota: if kind == Kind::Audio { AUDIO_QUOTA } else { VIDEO_QUOTA },
        }
    }

    pub fn first_init_received(&self) -> bool {
        self.first_init
    }

    /// The spec's append state is PARSING_MEDIA_SEGMENT.
    pub fn in_media_segment(&self) -> bool {
        self.reader.in_media_segment()
    }

    /// The mode attribute set (3.3 step 7): sequence mode starts a new group at the end of
    /// the last.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if mode == Mode::Sequence {
            self.group_start = Some(self.group_end);
        }
    }

    /// The timestampOffset attribute set (3.3 step 6): in sequence mode a new group starts.
    pub fn set_offset(&mut self, offset: Time) {
        self.offset = offset;
        if self.mode == Mode::Sequence {
            self.group_start = Some(offset);
        }
    }

    /// The segment parser loop (3.5.1) over newly appended bytes, with the initialization
    /// segment received (3.5.7) and coded frame processing (3.5.8) for what it finds.
    pub fn append(&mut self, data: &[u8]) -> Result<Appended, AppendError> {
        let segments = self.reader.push(data).map_err(AppendError::Parse)?;
        let mut out = Appended::default();
        for s in segments {
            match s {
                Segment::Init(init) => {
                    let first = !self.first_init;
                    self.init(&init)?;
                    out.inits.push((init, first));
                },
                Segment::Frames(frames) => {
                    for f in frames {
                        if self.frame(f) {
                            out.added += 1;
                        }
                    }
                },
            }
        }
        Ok(out)
    }

    /// 3.5.7: the first initialization segment makes the track buffers; later ones must have
    /// as many tracks of each kind, matched by kind when there is one of it, else by id.
    fn init(&mut self, init: &InitSegment) -> Result<(), AppendError> {
        // 3.5.7: an audio or video codec the user agent cannot play is an append error.
        if let Some(t) = init
            .tracks
            .iter()
            .find(|t| t.kind != Kind::Text && matches!(t.codec, crate::Codec::Other(_)))
        {
            return Err(AppendError::Tracks(format!("a track of codec {}", t.codec.name())));
        }
        if !self.first_init {
            self.tracks = init.tracks.iter().cloned().map(TrackBuffer::new).collect();
            self.first_init = true;
            return Ok(());
        }
        for kind in [Kind::Audio, Kind::Video, Kind::Text] {
            let old = self.tracks.iter().filter(|t| t.track.kind == kind).count();
            let new = init.tracks.iter().filter(|t| t.kind == kind).count();
            if old != new {
                return Err(AppendError::Tracks(format!(
                    "{new} {kind:?} tracks where the first initialization segment had {old}"
                )));
            }
        }
        for t in &init.tracks {
            let one = self.tracks.iter().filter(|b| b.track.kind == t.kind).count() == 1;
            let i = if one {
                self.tracks.iter().position(|b| b.track.kind == t.kind)
            } else {
                self.tracks.iter().position(|b| b.track.id == t.id)
            };
            let Some(i) = i else {
                return Err(AppendError::Tracks(format!("track {} is not one of the first initialization segment's", t.id)));
            };
            self.tracks[i].track = t.clone();
        }
        for b in &mut self.tracks {
            b.need_key = true;
        }
        Ok(())
    }

    /// 3.5.8 for one coded frame; whether it was added.
    fn frame(&mut self, f: Frame) -> bool {
        let Some(i) = self.tracks.iter().position(|b| b.track.id == f.track) else {
            return false;
        };
        let (mut pts, mut dts);
        loop {
            // step 1.2 (sequence mode): a new coded frame group starts where the last ended
            if self.mode == Mode::Sequence {
                if let Some(start) = self.group_start.take() {
                    self.offset = start - f.pts;
                    self.group_end = start;
                    for b in &mut self.tracks {
                        b.need_key = true;
                    }
                }
            }
            pts = f.pts.saturating_add(self.offset);
            dts = f.dts.saturating_add(self.offset);
            let b = &self.tracks[i];
            // step 6: a frame out of order, or after a gap of more than two frames
            let jump = match (b.last_dts, b.last_duration) {
                (Some(last), Some(d)) => dts < last || dts - last > d.saturating_mul(2),
                _ => false,
            };
            if !jump {
                break;
            }
            match self.mode {
                Mode::Segments => self.group_end = pts,
                Mode::Sequence => self.group_start = Some(self.group_end),
            }
            for b in &mut self.tracks {
                b.forget_last();
            }
        }
        let end = pts.saturating_add(f.duration);
        let b = &mut self.tracks[i];
        // step 8: outside the append window
        if pts < self.window_start || end > self.window_end {
            b.need_key = true;
            return false;
        }
        // step 9: a group starts with a key frame
        if b.need_key {
            if !f.key {
                return false;
            }
            b.need_key = false;
        }
        // steps 13-15: frames it overlaps, and those that need them
        let mut gone = Vec::new();
        if b.last_dts.is_none() && b.track.kind == Kind::Video {
            // the frame this one starts inside of, when it starts within 1 microsecond of it
            let lo = pts.saturating_sub(b.pts_after).saturating_sub(10 * crate::SECOND);
            for (p, o) in b.frames.range((lo, 0)..(pts.saturating_add(b.pts_before).saturating_add(1), 0)) {
                if o.pts <= pts && pts < o.end() && pts < o.pts + 1000 {
                    gone.push(*p);
                }
            }
        }
        match b.highest_end {
            None => gone.extend(b.presented_in(pts, end)),
            Some(h) if h <= pts => gone.extend(b.presented_in(h, end)),
            Some(_) => {},
        }
        if !gone.is_empty() {
            gone.sort_unstable();
            gone.dedup();
            b.take(&gone);
        }
        // steps 16-19
        b.last_dts = Some(dts);
        b.last_duration = Some(f.duration);
        b.highest_end = Some(b.highest_end.map_or(end, |h| h.max(end)));
        self.group_end = self.group_end.max(end);
        b.add(Frame { pts, dts, ..f });
        true
    }

    /// changeType() (3.3): a new byte stream format for what comes next; the parser starts
    /// over and the next frames of each track start a new group.
    pub fn change_type(&mut self, format: Format) {
        self.reset_parser();
        self.reader = Reader::new(format);
        if self.mode == Mode::Sequence {
            self.group_start = Some(self.group_end);
        }
    }

    /// The spec's reset parser state (3.5.2), as `abort()` and a change of `mode` or
    /// `timestampOffset` mid-segment need.
    pub fn reset_parser(&mut self) {
        for b in &mut self.tracks {
            b.forget_last();
        }
        self.reader.reset();
    }

    /// Coded frame removal (3.5.9) of [start, end); whether anything went.
    pub fn remove(&mut self, start: Time, end: Time) -> bool {
        let mut any = false;
        for b in &mut self.tracks {
            // up to the next key frame at or after `end`, or to the end of the buffer
            let mut until = Time::MAX;
            let lo = end.saturating_sub(b.pts_after);
            for (_, f) in b.frames.range((lo, 0)..) {
                if f.key && f.pts >= end {
                    until = f.pts;
                    break;
                }
            }
            let places = b.presented_in(start, until);
            if !places.is_empty() {
                any |= b.take(&places);
                // a group after the removed frames starts with a key frame again
                b.need_key = true;
            }
        }
        any
    }

    pub fn bytes(&self) -> usize {
        self.tracks.iter().map(|b| b.bytes).sum()
    }

    /// Coded frame eviction (3.5.11) before `incoming` more bytes: the frames before `now`
    /// go first, a group of pictures at a time from the oldest, keeping what plays now; then
    /// those furthest after it. Whether there is room afterwards (else QuotaExceededError).
    pub fn evict(&mut self, now: Time, incoming: usize) -> bool {
        if self.bytes() + incoming <= self.quota {
            return true;
        }
        // where groups of pictures start, in the track whose key frames are rarest
        let keys: Vec<Time> = self
            .tracks
            .iter()
            .min_by_key(|b| b.frames.values().filter(|f| f.key).count())
            .map(|b| {
                let mut k: Vec<Time> = b.frames.values().filter(|f| f.key).map(|f| f.pts).collect();
                k.sort_unstable();
                k
            })
            .unwrap_or_default();
        let first = self
            .tracks
            .iter()
            .filter_map(|b| b.frames.values().map(|f| f.pts).min())
            .min()
            .unwrap_or(0);
        // before now: up to the last key frame at or before it
        let before: Vec<Time> = keys.iter().copied().filter(|&k| k <= now && k > first).collect();
        for k in before {
            self.remove(first, k);
            if self.bytes() + incoming <= self.quota {
                return true;
            }
        }
        // after now: only ranges past the one that plays now (or next, when now is in a gap),
        // from the furthest back. What plays next and what the page has just appended there is
        // never thrown away for new bytes: the append fails with QuotaExceededError instead,
        // as Chrome does, and the page waits until playback frees room.
        let ranges = self.buffered(false);
        let keep_until = ranges
            .iter()
            .find(|r| r.1 > now)
            .map_or(Time::MAX, |r| r.1);
        let last = self
            .tracks
            .iter()
            .filter_map(|b| b.highest_end.or_else(|| b.frames.values().map(|f| f.end()).max()))
            .max()
            .unwrap_or(0);
        let after: Vec<Time> = keys.iter().rev().copied().filter(|&k| k >= keep_until).collect();
        for k in after {
            self.remove(k, last.saturating_add(1));
            if self.bytes() + incoming <= self.quota {
                return true;
            }
        }
        self.bytes() + incoming <= self.quota
    }

    /// The buffered ranges (3.3 `buffered`): the intersection of the track buffers' ranges.
    /// `ended`: the MediaSource has ended, so each track's last range reaches the highest end
    /// of all of them.
    pub fn buffered(&self, ended: bool) -> Vec<(Time, Time)> {
        if self.tracks.is_empty() {
            return Vec::new();
        }
        let highest = self.tracks.iter().filter_map(|b| b.ranges.last().map(|r| r.1)).max().unwrap_or(0);
        let lists: Vec<Vec<(Time, Time)>> = self
            .tracks
            .iter()
            .map(|b| {
                let mut r = b.ranges.clone();
                if ended {
                    if let Some(last) = r.last_mut() {
                        last.1 = last.1.max(highest);
                    }
                }
                r
            })
            .collect();
        let refs: Vec<&[(Time, Time)]> = lists.iter().map(|l| l.as_slice()).collect();
        intersect(&refs)
    }

    /// The highest presentation end of all the frames (for the duration's update, 3.5.7 and
    /// endOfStream).
    pub fn highest_end(&self) -> Option<Time> {
        self.tracks.iter().filter_map(|b| b.ranges.last().map(|r| r.1)).max()
    }

    /// The highest presentation time of any frame (the duration may not be set below it).
    pub fn highest_pts(&self) -> Option<Time> {
        self.tracks.iter().filter_map(TrackBuffer::highest_pts).max()
    }
}

impl TrackBuffer {
    /// The highest presentation time of its frames. Frames are kept by decode time and a frame's
    /// presentation time is at most `pts_after` past it, so only the last few are looked at.
    pub fn highest_pts(&self) -> Option<Time> {
        let mut best: Option<Time> = None;
        for (&(dts, _), f) in self.frames.iter().rev() {
            if best.is_some_and(|b| dts.saturating_add(self.pts_after) < b) {
                break;
            }
            best = Some(best.map_or(f.pts, |b| b.max(f.pts)));
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webm::write::*;
    use crate::{mp4, Codec, SECOND};

    #[test]
    fn highest_pts_is_the_last_frames_start() {
        let mut b = webm();
        assert_eq!(b.highest_pts(), None);
        b.append(&init()).unwrap();
        // video every 40 ms (the last at 960), audio every 20 ms (the last at 980)
        b.append(&cluster(0, 1000, true)).unwrap();
        assert_eq!(b.highest_pts(), Some(ms(980)));
        assert_eq!(b.highest_end(), Some(ms(1000)));
    }

    fn ms(t: Time) -> Time {
        t * 1_000_000
    }

    fn webm() -> Buffer {
        Buffer::new(Format::WebM, Kind::Video)
    }

    #[test]
    fn appended_segments_are_buffered() {
        let mut b = webm();
        let a = b.append(&init()).unwrap();
        assert_eq!(a.inits.len(), 1);
        assert!(a.inits[0].1, "the first initialization segment");
        b.append(&cluster(0, 1000, true)).unwrap();
        b.append(&cluster(1000, 1000, true)).unwrap();
        assert_eq!(b.buffered(false), vec![(0, ms(2000))]);
        // a gap: a cluster at 5 s
        b.append(&cluster(5000, 1000, true)).unwrap();
        assert_eq!(b.buffered(false), vec![(0, ms(2000)), (ms(5000), ms(6000))]);
        // filled in, out of order
        b.append(&cluster(2000, 1000, true)).unwrap();
        b.append(&cluster(4000, 1000, true)).unwrap();
        b.append(&cluster(3000, 1000, true)).unwrap();
        assert_eq!(b.buffered(false), vec![(0, ms(6000))]);
        assert_eq!(b.tracks[0].len(), 6 * 25);
        assert_eq!(b.tracks[1].len(), 6 * 50);
    }

    #[test]
    fn an_overlapping_append_replaces_what_it_covers() {
        let mut b = webm();
        b.append(&init()).unwrap();
        b.append(&cluster(0, 2000, true)).unwrap();
        let before = b.tracks[0].len();
        // a better picture for [1000, 1600): the old frames there go, and the old frames after
        // it up to the next key frame need them, so they go too (no key frame until 2000)
        b.append(&cluster(1000, 600, true)).unwrap();
        let v = &b.tracks[0];
        assert_eq!(v.len(), before - 25 + 15);
        let after_overlap: Vec<&Frame> = v.frames.values().filter(|f| f.pts >= ms(1600)).collect();
        assert!(after_overlap.is_empty());
        assert_eq!(b.buffered(false), vec![(0, ms(1600))]);
    }

    #[test]
    fn timestamp_offset_and_sequence_mode() {
        let mut b = webm();
        b.append(&init()).unwrap();
        b.set_offset(ms(10_000));
        b.append(&cluster(0, 1000, true)).unwrap();
        assert_eq!(b.buffered(false), vec![(ms(10_000), ms(11_000))]);

        let mut b = webm();
        b.append(&init()).unwrap();
        b.set_mode(Mode::Sequence);
        b.append(&cluster(5000, 1000, true)).unwrap();
        b.append(&cluster(0, 1000, true)).unwrap();
        b.append(&cluster(9000, 1000, true)).unwrap();
        assert_eq!(b.buffered(false), vec![(0, ms(3000))], "in sequence, whatever their times");
    }

    #[test]
    fn the_append_window_drops_frames_and_waits_for_a_key_frame() {
        let mut b = webm();
        b.append(&init()).unwrap();
        b.window_start = ms(500);
        b.window_end = ms(1500);
        b.append(&cluster(0, 1000, true)).unwrap();
        b.append(&cluster(1000, 1000, true)).unwrap();
        // video: the frames at 500..1000 are not key frames, so none of them; 1000..1500 are
        assert_eq!(b.tracks[0].ranges(), &[(ms(1000), ms(1480))]);
        assert_eq!(b.tracks[1].ranges(), &[(ms(500), ms(1500))]);
        assert_eq!(b.buffered(false), vec![(ms(1000), ms(1480))]);
    }

    #[test]
    fn removal_takes_to_the_next_key_frame() {
        let mut b = webm();
        b.append(&init()).unwrap();
        for c in 0..4 {
            b.append(&cluster(c * 1000, 1000, true)).unwrap();
        }
        assert!(b.remove(ms(1500), ms(2500)));
        // video: from 1500 to the key frame at 3000; audio: just [1500, 2500)
        assert_eq!(b.tracks[0].ranges(), &[(0, ms(1520)), (ms(3000), ms(4000))]);
        assert_eq!(b.tracks[1].ranges(), &[(0, ms(1500)), (ms(2500), ms(4000))]);
        assert_eq!(b.buffered(false), vec![(0, ms(1500)), (ms(3000), ms(4000))]);
        assert!(!b.remove(ms(8000), ms(9000)));
    }

    #[test]
    fn eviction_keeps_what_plays_now() {
        let mut b = webm();
        b.append(&init()).unwrap();
        for c in 0..20 {
            b.append(&cluster(c * 1000, 1000, true)).unwrap();
        }
        let size = b.bytes();
        b.quota = size;
        // room for one more second: the oldest second goes
        assert!(b.evict(ms(10_500), size / 20));
        assert_eq!(b.buffered(false)[0].0, ms(1000));
        // all that is before now
        assert!(b.evict(ms(10_500), size / 2));
        let r = b.buffered(false);
        assert_eq!(r, vec![(ms(10_000), ms(20_000))]);
        // the range that plays now is never evicted: QuotaExceededError
        let left = b.bytes();
        assert!(!b.evict(ms(10_500), size));
        assert_eq!(b.bytes(), left);
        // a range after a gap goes, from the furthest back
        b.append(&cluster(30_000, 1000, true)).unwrap();
        b.append(&cluster(40_000, 1000, true)).unwrap();
        b.quota = b.bytes();
        assert!(b.evict(ms(10_500), size / 20));
        assert_eq!(b.buffered(false), vec![(ms(10_000), ms(20_000)), (ms(30_000), ms(31_000))]);
        // now in a gap: the range after it plays next and stays
        assert!(!b.evict(ms(25_000), size));
        assert_eq!(b.buffered(false)[1], (ms(30_000), ms(31_000)));
    }

    #[test]
    fn where_to_start_playing() {
        let mut b = webm();
        b.append(&init()).unwrap();
        b.append(&cluster(0, 1000, true)).unwrap();
        b.append(&cluster(1000, 1000, true)).unwrap();
        let v = &b.tracks[0];
        // at 1.5 s: from the key frame at 1 s
        let start = v.start_at(ms(1500)).unwrap();
        let next = v.frames_after(start).next().unwrap().1;
        assert_eq!((next.pts, next.key), (ms(1000), true));
        // at 0: from the first frame
        assert_eq!(v.start_at(0).unwrap(), None);
        // past the end: nothing
        assert!(v.start_at(ms(5000)).is_none());
    }

    #[test]
    fn a_second_init_segment_must_match_the_first() {
        let mut b = webm();
        b.append(&init()).unwrap();
        let a = b.append(&init()).unwrap();
        assert!(!a.inits[0].1);
        let mut m = Buffer::new(Format::Mp4, Kind::Video);
        m.append(&mp4::write::init()).unwrap();
        m.append(&mp4::write::fragment(0, 30)).unwrap();
        m.append(&mp4::write::fragment(1, 30)).unwrap();
        assert_eq!(m.tracks[0].track.codec, Codec::H264);
        let r = m.tracks[0].ranges();
        // video with B-frames: presented from 1/30 s on (offsets of a frame)
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, 33_333_333);
        assert!(r[0].1 >= 2 * SECOND - 1);
    }

    #[test]
    fn hours_of_appends_stay_fast_and_bounded() {
        let mut b = webm();
        b.append(&init()).unwrap();
        b.quota = 2 << 20;
        let start = std::time::Instant::now();
        for c in 0..3600 {
            let now = ms(c * 1000);
            let seg = cluster(c as u64 * 1000, 1000, true);
            assert!(b.evict(now, seg.len()));
            b.append(&seg).unwrap();
            let _ = b.buffered(false);
        }
        assert!(b.bytes() <= 2 << 20);
        let limit = if cfg!(debug_assertions) { 60 } else { 10 };
        assert!(start.elapsed().as_secs() < limit, "{:?}", start.elapsed());
    }

    #[test]
    fn ranges_join_and_intersect() {
        let mut r = Vec::new();
        join(&mut r, 10, 20, 1);
        join(&mut r, 40, 50, 1);
        join(&mut r, 25, 30, 1);
        assert_eq!(r, vec![(10, 20), (25, 30), (40, 50)]);
        join(&mut r, 20, 40, 1);
        assert_eq!(r, vec![(10, 50)]);
        cut(&mut r, 15, 20);
        cut(&mut r, 45, 60);
        assert_eq!(r, vec![(10, 15), (20, 45)]);
        assert_eq!(intersect(&[&[(0, 10), (20, 30)], &[(5, 25)]]), vec![(5, 10), (20, 25)]);
    }
}

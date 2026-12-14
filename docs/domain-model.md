# Snap Clip Domain Model — Phase 2

## Scope and boundaries

`snapclip-domain` owns validated, platform-independent project and timeline values. It has no GUI, FFmpeg, audio-device, native-library, filesystem, or async-runtime dependency. It stores metadata supplied by other layers; it does not inspect media files, compute fingerprints, or read/write project files.

The public modules cover:

- `ids`: caller-supplied opaque `ProjectId`, `MediaId`, `TrackId`, and `ClipId`.
- `time`: project `MediaTime`, rational `FrameRate`, source `TimeBase`, and signed `StreamPts`.
- `media`: UTF-8 paths, optional metadata, and safe probe summaries.
- `track` / `clip`: typed track settings and media-ID-referencing timeline clips.
- `project`: project structure, editing operations, and cross-record validation.
- `serialization`: human-readable JSON conversion only; no file I/O.

## Invariants and editing behavior

- IDs are nonempty strings, supplied by callers, and unique within each ID category in a project. No UUID parsing or ID generation is performed.
- Canvas width and height must be nonzero. No additional project-size, track-count, or clip-count limits are imposed.
- A `Video` track carries visibility state; an `Audio` track carries mute state and linear gain. Audio clips may have their own optional linear gain; video clips cannot.
- Video track order is ascending from bottom to top for compositing. Audio tracks are simultaneous mix participants; their order does not determine whether they are mixed.
- Clips reference an existing `MediaAsset` by `MediaId`. Their source range is half-open and nonempty. Their duration is computed as `source_out - source_in`; their timeline end is computed as `timeline_start + duration`.
- Timeline intervals use `[start, end)`: adjacent clips are permitted, overlaps on the same track are rejected, and overlaps across tracks are permitted.
- Clips within each track are kept in ascending timeline-start order. `Project::validate` checks references, order, duplicate IDs, clip/track kind compatibility, source bounds when probe duration is known, overlaps, checked end arithmetic, and stored project duration.
- Adding, moving, trimming, or splitting clips extends project duration when necessary. Removing or moving clips does not shorten the duration or erase a blank tail. Removing a track also removes its clips but leaves media assets.
- `Clip::trim_to` requires the caller to provide the new timeline start and both source bounds explicitly; the domain does not infer which trim edge should remain anchored. Splitting keeps the original ID on the left clip and requires a caller-supplied ID for the right clip.

## Time representation

- `MediaTime` stores a nonnegative `u64` count of nanoseconds. This gives an inherent representable range of 0 through `u64::MAX` nanoseconds; it is not an additional project-duration policy.
- All additions, subtractions, frame conversions, and PTS conversions are checked. Negative values, invalid ratios, and overflow return `TimeError`.
- `FrameRate` is a positive rational reduced to canonical form (for example, `48000/2002` becomes `24000/1001`). A frame timestamp is computed from its absolute frame index:

  `round_ties_even(frame_index * denominator * 1_000_000_000 / numerator)`

- `TimeBase` is a positive rational retained exactly as supplied; unlike `FrameRate`, it is not normalized.
- `StreamPts` retains signed raw PTS and its source time base. Converting a negative PTS to project `MediaTime` returns an explicit negative-time error. `StreamSummary` stores optional raw start PTS and time base separately; a stored PTS requires a time base, and `start_timestamp()` provides the paired conversion value.
- Rational conversions use integer arithmetic and nearest rounding, ties-to-even. Frame timestamps are derived from absolute frame indices, not accumulated rounded frame durations. Average/nominal FPS fields in probe metadata are descriptive; they do not replace VFR timestamps.

## Gain and media metadata

- `LinearGain` is a finite, nonnegative `f32`; `1.0` is unity. There is no arbitrary upper limit in this phase, and no dB conversion or audio processing is performed.
- `MediaAsset.path` and its optional fallback path are UTF-8 strings. Relative paths are preferred. Non-UTF-8 path conversion and filesystem access are deferred to a later layer and must not use lossy conversion.
- `modified_time_unix_ms`, file size, and `Fingerprint { scheme, value }` are optional metadata only. The domain does not choose or run a fingerprinting algorithm.
- The stable v1 `ProbeSummary` fields are optional container format and duration plus stream summaries. Each stream has an index, optional time base/raw start PTS/duration, and typed video, audio, or other details. Video details include codec label, dimensions, pixel format, and optional average/nominal rational frame rates. Audio details include codec label, sample rate, channel count, and channel layout. Values are safe Rust metadata only, never FFmpeg types or pointers.

## JSON schema

- `Project.schema_version` is required and initialized to `1`.
- JSON output is pretty-printed for reviewable diffs. `to_json` validates before serialization; `from_json` decodes into a private wire representation, validates it, and only then returns a `Project`.
- Unknown fields and schema versions other than `1` are rejected. Schema migration belongs to the later project-file phase.
- Integer nanoseconds, normalized rational frame rates, original time bases, raw signed PTS, typed IDs, project settings, media metadata, tracks, and clips are serialized as domain values.
- JSON parsing/serialization errors are returned explicitly. No file read/write API is exposed here.

## Dependencies and intentionally deferred work

The only direct external dependencies are the approved, exact-version `serde` and `serde_json` dependencies in `snapclip-domain`, with defaults disabled and only the planned `derive`/`std` features enabled. The crate does not depend on `egui`, `eframe`, `rsmpeg`, CPAL, or an async runtime.

Project file I/O, schema migrations, media probing, fingerprint computation, playback, audio mixing, UI, FFI, undo/redo history, and media export remain out of scope.

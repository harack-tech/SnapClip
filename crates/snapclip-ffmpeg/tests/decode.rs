use std::{
    env,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use snapclip_ffmpeg::{
    AudioDecoder, AudioDecoderConfig, DecodeErrorKind, OutputChannelLayout, VideoDecoder,
    VideoPixelFormat,
};

fn fixture(name: &str) -> PathBuf {
    let directory = env::var_os("SNAPCLIP_TEST_FIXTURE_DIR")
        .map(PathBuf::from)
        .expect("fixture directory must be set by the documented test command");
    directory.join(name)
}

fn drain_audio(decoder: &mut AudioDecoder) -> Vec<snapclip_ffmpeg::AudioChunk> {
    let mut chunks = Vec::new();
    while let Some(chunk) = decoder.next_chunk().expect("audio decode should succeed") {
        assert!(chunk.sample_frames() > 0);
        assert!(chunk.sample_frames() * 1_000 <= chunk.sample_rate() as usize * 100);
        assert_eq!(
            chunk.samples().len(),
            chunk.sample_frames() * usize::from(chunk.channel_count())
        );
        chunks.push(chunk);
    }
    chunks
}

#[test]
fn video_decoder_drains_the_complete_file_with_monotonic_pts() {
    let mut decoder = VideoDecoder::open(&fixture("mp4-h264-aac.mp4"), 0)
        .expect("H.264 video stream should open");
    let mut frames = Vec::new();
    while let Some(frame) = decoder.next_frame().expect("video decode should succeed") {
        frames.push(frame);
    }
    assert_eq!(frames.len(), 25);
    let pts = frames
        .iter()
        .map(|frame| frame.timestamp().expect("fixture frame has PTS").pts())
        .collect::<Vec<_>>();
    assert!(pts.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(decoder.next_frame().expect("EOF remains stable").is_none());
}

#[test]
fn vfr_pts_spacing_is_preserved_and_preview_is_rgba8() {
    let mut vfr = VideoDecoder::open(&fixture("vfr.mkv"), 0).expect("VFR video stream should open");
    let mut pts = Vec::new();
    while let Some(frame) = vfr.next_frame().expect("VFR decode should succeed") {
        pts.push(frame.timestamp().expect("VFR frame has PTS").pts());
    }
    let intervals = pts
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect::<Vec<_>>();
    assert!(intervals.len() >= 2);
    assert!(intervals.iter().any(|interval| *interval != intervals[0]));

    let mut scaled = VideoDecoder::open(&fixture("high-resolution.mkv"), 0)
        .expect("high-resolution stream should open");
    let frame = scaled
        .next_frame()
        .expect("high-resolution decode should succeed")
        .expect("fixture contains video");
    assert_eq!((frame.width(), frame.height()), (1_280, 720));
    assert_eq!(frame.pixel_format(), VideoPixelFormat::Rgba8);
    assert_eq!(
        frame.rgba().len(),
        frame.width() as usize * frame.height() as usize * 4
    );
    assert!(frame
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|rgba| rgba[3] == u8::MAX));
    assert!(scaled
        .next_frame()
        .expect("remaining frames should decode")
        .is_some());

    let mut native = VideoDecoder::open(&fixture("mp4-h264-aac.mp4"), 0)
        .expect("small source stream should open");
    let frame = native
        .next_frame()
        .expect("small source decode should succeed")
        .expect("fixture contains video");
    assert_eq!((frame.width(), frame.height()), (160, 90));
    assert_eq!(frame.rgba().len(), 160 * 90 * 4);
}

#[test]
fn audio_decoder_converts_rate_and_channels_and_flushes_delayed_samples() {
    let mut mono = AudioDecoder::open(
        &fixture("audio-only.wav"),
        0,
        AudioDecoderConfig {
            output_sample_rate: None,
            output_channel_layout: OutputChannelLayout::Mono,
        },
    )
    .expect("48 kHz mono WAV should open");
    let mono_chunks = drain_audio(&mut mono);
    assert!(!mono_chunks.is_empty());
    assert!(mono_chunks
        .iter()
        .all(|chunk| chunk.sample_rate() == 48_000 && chunk.channel_count() == 1));
    assert_eq!(
        mono_chunks
            .iter()
            .map(|chunk| chunk.sample_frames())
            .sum::<usize>(),
        48_000
    );

    let mut resampled = AudioDecoder::open(
        &fixture("audio-44100-stereo.wav"),
        0,
        AudioDecoderConfig {
            output_sample_rate: Some(48_000),
            output_channel_layout: OutputChannelLayout::Mono,
        },
    )
    .expect("44.1 kHz stereo WAV should open");
    let resampled_chunks = drain_audio(&mut resampled);
    let resampled_frames = resampled_chunks
        .iter()
        .map(|chunk| chunk.sample_frames())
        .sum::<usize>();
    assert!((47_990..=48_010).contains(&resampled_frames));
    assert!(resampled_chunks
        .iter()
        .all(|chunk| chunk.sample_rate() == 48_000 && chunk.channel_count() == 1));

    let mut preserved = AudioDecoder::open(
        &fixture("audio-44100-stereo.wav"),
        0,
        AudioDecoderConfig::default(),
    )
    .expect("44.1 kHz stereo WAV should open with source defaults");
    let preserved_chunks = drain_audio(&mut preserved);
    assert_eq!(
        preserved_chunks
            .iter()
            .map(|chunk| chunk.sample_frames())
            .sum::<usize>(),
        44_100
    );
    assert!(preserved_chunks
        .iter()
        .all(|chunk| chunk.sample_rate() == 44_100 && chunk.channel_count() == 2));

    let mut delayed = AudioDecoder::open(
        &fixture("mp4-h264-aac.mp4"),
        1,
        AudioDecoderConfig::default(),
    )
    .expect("AAC audio stream should open");
    let delayed_chunks = drain_audio(&mut delayed);
    let delayed_frames = delayed_chunks
        .iter()
        .map(|chunk| chunk.sample_frames())
        .sum::<usize>();
    assert_eq!(delayed_frames, 48_128);
    assert!(delayed_chunks
        .iter()
        .all(|chunk| { chunk.sample_rate() == 48_000 && chunk.channel_count() == 2 }));
    assert!(delayed_chunks
        .iter()
        .all(|chunk| chunk.timestamp().is_some()));
    assert!(delayed.next_chunk().expect("EOF remains stable").is_none());
}

#[test]
fn multichannel_audio_is_downmixed_to_configured_stereo() {
    let mut decoder = AudioDecoder::open(
        &fixture("audio-5.1.wav"),
        0,
        AudioDecoderConfig {
            output_sample_rate: None,
            output_channel_layout: OutputChannelLayout::Stereo,
        },
    )
    .expect("5.1 WAV should open");
    let chunks = drain_audio(&mut decoder);
    assert!(!chunks.is_empty());
    assert!(chunks
        .iter()
        .all(|chunk| chunk.sample_rate() == 48_000 && chunk.channel_count() == 2));
    assert!(chunks
        .iter()
        .flat_map(|chunk| chunk.samples())
        .all(|value| value.is_finite()));
}

#[test]
fn decodes_video_on_a_caller_owned_worker_thread() {
    let path = fixture("mp4-h264-aac.mp4");
    let frame_count = std::thread::spawn(move || {
        let mut decoder = VideoDecoder::open(&path, 0).expect("worker opens decoder");
        let mut frame_count = 0usize;
        while decoder
            .next_frame()
            .expect("worker decodes frame")
            .is_some()
        {
            frame_count += 1;
        }
        frame_count
    })
    .join()
    .expect("decoder worker should exit normally");
    assert_eq!(frame_count, 25);
}

#[test]
fn measures_full_high_resolution_decode_throughput() {
    let mut decoder = VideoDecoder::open(&fixture("high-resolution.mkv"), 0)
        .expect("high-resolution stream should open");
    let started = Instant::now();
    let mut frames = 0usize;
    while decoder
        .next_frame()
        .expect("high-resolution decode should succeed")
        .is_some()
    {
        frames += 1;
    }
    let elapsed = started.elapsed();
    assert_eq!(frames, 25);
    eprintln!(
        "SNAPCLIP_DECODE_BENCH fixture=high-resolution.mkv input=1920x1080 output<=1280x720 frames={frames} elapsed_ms={}",
        elapsed.as_millis()
    );
}

#[test]
fn invalid_inputs_return_decode_errors_without_unbounded_work() {
    let missing = VideoDecoder::open(&fixture("missing-video.mp4"), 0)
        .err()
        .expect("missing input should fail");
    assert_eq!(*missing.kind(), DecodeErrorKind::OpenInput);

    let no_streams = VideoDecoder::open(&fixture("no-streams.mkv"), 0)
        .err()
        .expect("empty container should fail before stream access");
    assert_eq!(*no_streams.kind(), DecodeErrorKind::NoStreams);

    let corrupted = VideoDecoder::open(&fixture("corrupted.mp4"), 0)
        .err()
        .expect("corrupt input should fail structurally");
    assert_eq!(*corrupted.kind(), DecodeErrorKind::OpenInput);

    let unsupported = VideoDecoder::open(&fixture("unsupported-codec.mkv"), 0)
        .err()
        .expect("unsupported codec should fail structurally");
    assert_eq!(*unsupported.kind(), DecodeErrorKind::DecoderUnavailable);

    let wrong_kind = AudioDecoder::open(
        &fixture("mp4-h264-aac.mp4"),
        0,
        AudioDecoderConfig::default(),
    )
    .err()
    .expect("video stream cannot be opened as audio");
    assert_eq!(*wrong_kind.kind(), DecodeErrorKind::WrongStreamKind);

    let invalid_config = AudioDecoder::open(
        &fixture("audio-only.wav"),
        0,
        AudioDecoderConfig {
            output_sample_rate: Some(0),
            output_channel_layout: OutputChannelLayout::Stereo,
        },
    )
    .err()
    .expect("zero output sample rate should fail");
    assert_eq!(*invalid_config.kind(), DecodeErrorKind::InvalidOutputConfig);

    let (sender, receiver) = mpsc::channel();
    let path = fixture("truncated.mp4");
    std::thread::spawn(move || {
        let result = match VideoDecoder::open(&path, 0) {
            Ok(mut decoder) => {
                let mut count = 0usize;
                loop {
                    match decoder.next_frame() {
                        Ok(Some(_)) if count < 100 => count += 1,
                        Ok(Some(_)) => break Err("decoder exceeded bounded test frame count"),
                        Ok(None) | Err(_) => break Ok(()),
                    }
                }
            }
            Err(_) => Ok(()),
        };
        let _ = sender.send(result);
    });
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("truncated input must terminate without an infinite loop")
        .expect("bounded decode should terminate");
}

#[cfg(target_os = "linux")]
#[test]
fn repeated_decoder_drop_releases_input_file_descriptors() {
    struct TempFileGuard(std::path::PathBuf);
    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn open_fd_count_for(target: &std::path::Path) -> usize {
        std::fs::read_dir("/proc/self/fd")
            .expect("Linux procfs descriptor table is available")
            .filter_map(Result::ok)
            .filter_map(|entry| std::fs::read_link(entry.path()).ok())
            .filter(|link| link == target)
            .count()
    }

    let unique_path =
        std::env::temp_dir().join(format!("snapclip-fd-leak-test-{}.mp4", std::process::id()));
    std::fs::copy(fixture("mp4-h264-aac.mp4"), &unique_path)
        .expect("test fixture should copy to a unique temp path");
    let _guard = TempFileGuard(unique_path.clone());
    let canonical_path =
        std::fs::canonicalize(&unique_path).expect("temp fixture path should canonicalize");

    assert_eq!(open_fd_count_for(&canonical_path), 0);
    for _ in 0..10 {
        let mut decoder = VideoDecoder::open(&canonical_path, 0).expect("video stream should open");
        assert!(decoder.next_frame().expect("frame should decode").is_some());
        drop(decoder);
    }
    let remaining = open_fd_count_for(&canonical_path);
    assert_eq!(
        remaining,
        0,
        "expected all descriptors for {} to be released, but {remaining} remained open",
        canonical_path.display()
    );
}

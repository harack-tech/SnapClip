use std::{env, path::PathBuf, time::Instant};

use snapclip_ffmpeg::{initialize, probe_path, DecoderAvailability, ProbeErrorKind, StreamKind};

fn fixture(name: &str) -> PathBuf {
    let directory = env::var_os("SNAPCLIP_TEST_FIXTURE_DIR")
        .map(PathBuf::from)
        .expect("fixture directory must be set by the documented test command");
    directory.join(name)
}

#[test]
fn runtime_reports_linked_ffmpeg_libraries() {
    let info = initialize().expect("FFmpeg runtime versions should agree with bindings");
    assert_eq!(info.ffmpeg_version, "8.0.1");
    assert!(info
        .libraries
        .iter()
        .any(|library| library.name == "avformat" && library.linked_version.major == 62));
}

#[test]
fn measures_probe_latency_for_reference_fixture() {
    let path = fixture("mp4-h264-aac.mp4");
    probe_path(&path).expect("reference fixture should probe before measurement");

    let iterations = 25_u32;
    let started = Instant::now();
    for _ in 0..iterations {
        probe_path(&path).expect("reference fixture should probe during measurement");
    }
    let total = started.elapsed();
    let average_micros = total.as_micros() / u128::from(iterations);
    eprintln!(
        "SNAPCLIP_PROBE_BENCH fixture=mp4-h264-aac.mp4 iterations={iterations} total_ms={} average_us={}",
        total.as_millis(),
        average_micros
    );
}

#[test]
fn probes_required_container_and_stream_fixtures() {
    for (name, expected_format, expected_streams) in [
        ("mp4-h264-aac.mp4", "mov,mp4,m4a,3gp,3g2,mj2", 2),
        ("mov-h264-aac.mov", "mov,mp4,m4a,3gp,3g2,mj2", 2),
        ("mkv-h264-aac.mkv", "matroska,webm", 2),
        ("avi-mpeg4.avi", "avi", 1),
        ("mjpeg.avi", "avi", 1),
        ("audio-only.mp3", "mp3", 1),
        ("audio-only.wav", "wav", 1),
        ("vfr.mkv", "matroska,webm", 1),
        ("video-only.mkv", "matroska,webm", 1),
        ("multiple-audio.mkv", "matroska,webm", 3),
        ("rotation.mp4", "mov,mp4,m4a,3gp,3g2,mj2", 2),
    ] {
        let info = probe_path(&fixture(name))
            .unwrap_or_else(|error| panic!("expected metadata from {name}: {error}"));
        assert!(expected_format
            .split(',')
            .any(|format| info.format_name.contains(format)));
        assert_eq!(info.streams.len(), expected_streams, "{name}");
    }

    let video = probe_path(&fixture("mp4-h264-aac.mp4")).expect("valid MP4 should be probed");
    let video_stream = video
        .streams
        .iter()
        .find(|stream| stream.kind == StreamKind::Video)
        .expect("MP4 fixture has video");
    assert_eq!(
        video_stream.video.as_ref().and_then(|video| video.width),
        Some(160)
    );
    assert!(video_stream.time_base.is_some());
    assert!(matches!(
        video_stream.decoder,
        DecoderAvailability::Available { .. }
    ));

    let multi =
        probe_path(&fixture("multiple-audio.mkv")).expect("multi-audio fixture should be probed");
    assert_eq!(
        multi
            .streams
            .iter()
            .filter(|stream| stream.kind == StreamKind::Audio)
            .count(),
        2
    );

    let rotated = probe_path(&fixture("rotation.mp4")).expect("rotation fixture should be probed");
    assert!(rotated
        .streams
        .iter()
        .find_map(|stream| stream.video.as_ref())
        .and_then(|video| video.display_matrix.as_ref())
        .is_some());
}

#[test]
fn reports_structured_failures_for_invalid_inputs() {
    for name in ["corrupted.mp4", "truncated.mp4"] {
        assert!(
            probe_path(&fixture(name)).is_err(),
            "expected malformed fixture to fail: {name}"
        );
    }

    let no_streams = probe_path(&fixture("no-streams.mkv"))
        .expect_err("valid empty Matroska input should report no streams");
    assert_eq!(*no_streams.kind(), ProbeErrorKind::NoStreams);

    let unsupported = probe_path(&fixture("unsupported-codec.mkv"))
        .expect("unknown codec should not discard stream metadata");
    assert_eq!(unsupported.streams.len(), 1);
    assert!(matches!(
        unsupported.streams[0].decoder,
        DecoderAvailability::Unavailable { .. }
    ));

    let missing = probe_path(&fixture("missing-file.mp4"))
        .expect_err("missing file should return a structured error");
    assert_eq!(*missing.kind(), ProbeErrorKind::OpenInput);
}

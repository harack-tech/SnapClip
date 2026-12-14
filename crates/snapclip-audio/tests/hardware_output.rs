use std::{
    f32::consts::TAU,
    thread,
    time::{Duration, Instant},
};

use snapclip_audio::{AudioHealth, AudioMixer, AudioOutput, MixInput, PcmBlock};
use snapclip_domain::{Clip, ClipId, LinearGain, MediaId, MediaTime, Track, TrackId, TrackKind};

#[test]
#[ignore = "requires an explicit physical audio-output test"]
fn plays_single_and_four_track_signals_and_stops_without_panicking() {
    assert!(
        matches!(
            std::env::var("SNAPCLIP_RUN_AUDIO_HARDWARE_TESTS"),
            Ok(value) if value == "1"
        ),
        "set SNAPCLIP_RUN_AUDIO_HARDWARE_TESTS=1 to enable audio playback"
    );

    let mut output = AudioOutput::open_default().expect("default output must open");
    let config = output.config();
    let info = output.device_info().expect("device details");
    assert_eq!(info.selected_config(), Some(config));
    println!("device: {}; config: {config:?}", info.name());

    let sample_frames = usize::try_from(config.sample_rate() / 10).expect("frame count fits");
    let sample_frames_u64 = u64::try_from(sample_frames).expect("frame count fits");
    let channels = usize::from(config.channels());
    let tracks = (0_u8..4)
        .map(|index| {
            let track_id = TrackId::new(format!("hardware-track-{index}")).expect("track ID");
            let track = Track::new(
                track_id.clone(),
                format!("Audio {index}"),
                TrackKind::Audio {
                    muted: false,
                    gain: LinearGain::unity(),
                },
            );
            let clip = Clip::new(
                ClipId::new(format!("hardware-clip-{index}")).expect("clip ID"),
                MediaId::new(format!("hardware-media-{index}")).expect("media ID"),
                track_id,
                MediaTime::ZERO,
                MediaTime::ZERO,
                MediaTime::from_nanos(100_000_000),
                None,
            )
            .expect("clip range");
            let frequency = 220.0 + f32::from(index) * 110.0;
            let mut samples = Vec::with_capacity(sample_frames * channels);
            for frame in 0..sample_frames {
                let phase = TAU * frequency * frame as f32 / config.sample_rate() as f32;
                let value = phase.sin() * 0.025;
                samples.extend(std::iter::repeat_n(value, channels));
            }
            let pcm = PcmBlock::new(
                MediaTime::ZERO,
                config.sample_rate(),
                config.channels(),
                samples,
            )
            .expect("bounded PCM block");
            (track, clip, pcm)
        })
        .collect::<Vec<_>>();
    let inputs = tracks
        .iter()
        .map(|(track, clip, pcm)| MixInput { track, clip, pcm })
        .collect::<Vec<_>>();
    let mixer = AudioMixer::new(config.sample_rate(), config.channels()).expect("selected config");

    let mut single_track_samples = vec![0.0; sample_frames * channels];
    mixer
        .mix_into(MediaTime::ZERO, &mut single_track_samples, &inputs[..1])
        .expect("single-track mix");
    let single_track_block = PcmBlock::new(
        MediaTime::ZERO,
        config.sample_rate(),
        config.channels(),
        single_track_samples,
    )
    .expect("single-track PCM block");
    output
        .write_pcm(&single_track_block)
        .expect("queue accepts single-track signal");
    output.play().expect("single-track stream starts");
    wait_for_rendered_frames(&output, sample_frames_u64, Duration::from_secs(5));
    output.stop().expect("single-track stream stops");
    output
        .reinitialize()
        .expect("stream reinitializes for four tracks");
    assert_eq!(output.config(), config);

    let mut mixed = vec![0.0; sample_frames * channels];
    mixer
        .mix_into(MediaTime::ZERO, &mut mixed, &inputs)
        .expect("four-track mix");
    let block = PcmBlock::new(
        MediaTime::ZERO,
        config.sample_rate(),
        config.channels(),
        mixed,
    )
    .expect("mixed PCM block");
    output.write_pcm(&block).expect("queue accepts test signal");
    output.play().expect("stream starts");
    wait_for_rendered_frames(&output, sample_frames_u64, Duration::from_secs(5));

    let underrun_deadline = Instant::now() + Duration::from_secs(2);
    while output.diagnostics().underrun_callbacks == 0 && Instant::now() < underrun_deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(output.diagnostics().underrun_callbacks > 0);

    let callback_observation_deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < callback_observation_deadline {
        thread::sleep(Duration::from_millis(10));
    }

    output.pause().expect("stream pauses");
    let paused_frames = output.diagnostics().rendered_sample_frames;
    thread::sleep(Duration::from_millis(40));
    assert_eq!(output.diagnostics().rendered_sample_frames, paused_frames);

    output.play().expect("stream resumes");
    thread::sleep(Duration::from_millis(20));
    assert!(output.diagnostics().rendered_sample_frames >= paused_frames);

    output.stop().expect("stream stops");
    assert_eq!(output.diagnostics().health, AudioHealth::Stopped);
    assert_eq!(output.diagnostics().rendered_sample_frames, 0);

    output.reinitialize().expect("stream reinitializes");
    assert_eq!(output.diagnostics().health, AudioHealth::Ready);
    output.stop().expect("reinitialized stream stops");
}

fn wait_for_rendered_frames(output: &AudioOutput, target: u64, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while output.diagnostics().rendered_sample_frames < target && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        output.diagnostics().rendered_sample_frames >= target,
        "device callback did not consume the queued signal"
    );
}

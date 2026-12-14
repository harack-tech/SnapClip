use crate::{
    from_json, to_json, AudioStreamSummary, Canvas, Clip, ClipId, DomainError, Fingerprint,
    FrameRate, LinearGain, MediaAsset, MediaId, MediaTime, PreviewQuality, ProbeSummary, Project,
    ProjectId, ProjectSettings, StreamDetails, StreamPts, StreamSummary, TimeBase, TimeError,
    Track, TrackId, TrackKind, VideoStreamSummary, CURRENT_SCHEMA_VERSION,
};

fn project() -> Project {
    Project::new(
        ProjectId::new("project-1").expect("test project ID is valid"),
        "Test project",
        Canvas::new(1920, 1080).expect("test canvas is valid"),
        FrameRate::new(30, 1).expect("test frame rate is valid"),
        ProjectSettings {
            preview_quality: PreviewQuality::P720,
        },
    )
}

fn add_media(project: &mut Project) -> MediaId {
    let media_id = MediaId::new("media-1").expect("test media ID is valid");
    project
        .add_media_asset(
            MediaAsset::new(media_id.clone(), "assets/clip.mp4").expect("test media path is valid"),
        )
        .expect("test media asset can be added");
    media_id
}

fn add_video_track(project: &mut Project, id: &str) -> TrackId {
    let track_id = TrackId::new(id).expect("test track ID is valid");
    project
        .add_track(Track::new(
            track_id.clone(),
            id,
            TrackKind::Video { visible: true },
        ))
        .expect("test track can be added");
    track_id
}

fn make_clip(
    id: &str,
    media_id: &MediaId,
    track_id: &TrackId,
    timeline_start: u64,
    source_in: u64,
    source_out: u64,
) -> Clip {
    Clip::new(
        ClipId::new(id).expect("test clip ID is valid"),
        media_id.clone(),
        track_id.clone(),
        MediaTime::from_nanos(timeline_start),
        MediaTime::from_nanos(source_in),
        MediaTime::from_nanos(source_out),
        None,
    )
    .expect("test clip range is valid")
}

#[test]
fn empty_project_has_schema_and_no_timeline_content() {
    let project = project();

    assert_eq!(project.schema_version(), CURRENT_SCHEMA_VERSION);
    assert!(project.media_assets().is_empty());
    assert!(project.tracks().is_empty());
    assert_eq!(project.duration(), MediaTime::ZERO);
    project.validate().expect("empty project is valid");
}

#[test]
fn tracks_can_be_added_removed_and_reordered_with_typed_state() {
    let mut project = project();
    let video_id = add_video_track(&mut project, "video");
    let audio_id = TrackId::new("audio").expect("test track ID is valid");
    let audio_gain = LinearGain::new(0.75).expect("test gain is valid");
    project
        .add_track(Track::new(
            audio_id.clone(),
            "Audio",
            TrackKind::Audio {
                muted: true,
                gain: audio_gain,
            },
        ))
        .expect("audio track can be added");

    project
        .reorder_track(&audio_id, 0)
        .expect("track can be reordered");
    assert_eq!(project.tracks()[0].track_id(), &audio_id);
    assert_eq!(project.tracks()[0].order(), 0);
    assert!(matches!(
        project.tracks()[0].kind(),
        TrackKind::Audio { muted: true, gain } if gain.value() == 0.75
    ));

    let removed = project
        .remove_track(&video_id)
        .expect("video track can be removed");
    assert_eq!(removed.track_id(), &video_id);
    assert_eq!(project.tracks()[0].order(), 0);
    project.validate().expect("updated track order is valid");
}

#[test]
fn clips_can_be_placed_and_moved_without_shrinking_project_duration() {
    let mut project = project();
    let media_id = add_media(&mut project);
    let track_id = add_video_track(&mut project, "video");
    let destination_track_id = add_video_track(&mut project, "destination");
    let clip = make_clip("clip", &media_id, &track_id, 0, 0, 5_000_000_000);
    let clip_id = clip.clip_id().clone();
    project
        .add_clip(&track_id, clip)
        .expect("clip can be placed");
    assert_eq!(project.duration(), MediaTime::from_nanos(5_000_000_000));

    project
        .move_clip(&clip_id, &track_id, MediaTime::from_nanos(1_000_000_000))
        .expect("clip can be moved");
    assert_eq!(
        project.tracks()[0].clips()[0].timeline_start().as_nanos(),
        1_000_000_000
    );
    assert_eq!(project.duration(), MediaTime::from_nanos(6_000_000_000));

    project
        .move_clip(&clip_id, &track_id, MediaTime::ZERO)
        .expect("clip can be moved back");
    assert_eq!(project.duration(), MediaTime::from_nanos(6_000_000_000));
    project
        .move_clip(&clip_id, &destination_track_id, MediaTime::ZERO)
        .expect("clip can move between tracks");
    assert!(project.tracks()[0].clips().is_empty());
    assert_eq!(project.tracks()[1].clips()[0].clip_id(), &clip_id);
    project.validate().expect("moved project is valid");
}

#[test]
fn same_track_overlap_is_rejected_but_adjacent_clips_are_allowed() {
    let mut project = project();
    let media_id = add_media(&mut project);
    let track_id = add_video_track(&mut project, "video");
    project
        .add_clip(
            &track_id,
            make_clip("first", &media_id, &track_id, 0, 0, 10),
        )
        .expect("first clip can be placed");
    project
        .add_clip(
            &track_id,
            make_clip("adjacent", &media_id, &track_id, 10, 10, 20),
        )
        .expect("half-open adjacent interval can be placed");

    let overlapping = make_clip("overlap", &media_id, &track_id, 9, 0, 2);
    assert!(matches!(
        project.add_clip(&track_id, overlapping),
        Err(DomainError::ClipOverlap)
    ));
}

#[test]
fn clips_on_different_tracks_may_overlap() {
    let mut project = project();
    let media_id = add_media(&mut project);
    let first_track = add_video_track(&mut project, "video-1");
    let second_track = add_video_track(&mut project, "video-2");

    project
        .add_clip(
            &first_track,
            make_clip("clip-1", &media_id, &first_track, 0, 0, 10),
        )
        .expect("first track clip can be placed");
    project
        .add_clip(
            &second_track,
            make_clip("clip-2", &media_id, &second_track, 5, 0, 10),
        )
        .expect("overlap on another track is valid");
    project.validate().expect("cross-track overlap is valid");
}

#[test]
fn trimming_and_splitting_preserve_source_mapping_and_validate_boundaries() {
    let mut project = project();
    let media_id = add_media(&mut project);
    let track_id = add_video_track(&mut project, "video");
    let clip_id = ClipId::new("clip").expect("test clip ID is valid");
    project
        .add_clip(&track_id, make_clip("clip", &media_id, &track_id, 0, 0, 10))
        .expect("clip can be placed");

    project
        .trim_clip(
            &clip_id,
            MediaTime::from_nanos(1),
            MediaTime::from_nanos(2),
            MediaTime::from_nanos(8),
        )
        .expect("explicit trim bounds are valid");
    assert_eq!(
        project.tracks()[0].clips()[0]
            .duration()
            .expect("trimmed clip duration is valid")
            .as_nanos(),
        6
    );

    let right_id = ClipId::new("right").expect("test clip ID is valid");
    project
        .split_clip(&clip_id, MediaTime::from_nanos(4), right_id.clone())
        .expect("clip can be split inside its timeline range");
    let clips = project.tracks()[0].clips();
    assert_eq!(clips.len(), 2);
    assert_eq!(clips[0].clip_id(), &clip_id);
    assert_eq!(clips[0].source_out(), MediaTime::from_nanos(5));
    assert_eq!(clips[1].clip_id(), &right_id);
    assert_eq!(clips[1].source_in(), MediaTime::from_nanos(5));
    assert_eq!(clips[1].timeline_start(), MediaTime::from_nanos(4));
    assert_eq!(
        clips[1].timeline_end().expect("split clip end is valid"),
        MediaTime::from_nanos(7)
    );

    assert!(matches!(
        project.split_clip(
            &clip_id,
            MediaTime::from_nanos(1),
            ClipId::new("invalid-split").expect("test clip ID is valid")
        ),
        Err(DomainError::InvalidSourceRange)
    ));
}

#[test]
fn rational_frame_rates_convert_from_absolute_frame_indices() {
    let frame_rates = [
        (24_000, 1_001),
        (24, 1),
        (25, 1),
        (30_000, 1_001),
        (30, 1),
        (50, 1),
        (60_000, 1_001),
        (60, 1),
    ];

    for (numerator, denominator) in frame_rates {
        let frame_rate =
            FrameRate::new(numerator, denominator).expect("listed frame rate is valid");
        let frame_count = u64::from(numerator);
        assert_eq!(
            frame_rate
                .time_at_frame(frame_count)
                .expect("frame time fits")
                .as_nanos(),
            u64::from(denominator) * 1_000_000_000
        );
    }

    assert_eq!(
        FrameRate::new(48_000, 2_002).expect("ratio is valid"),
        FrameRate::new(24_000, 1_001).expect("ratio is valid")
    );
    assert_eq!(
        FrameRate::new(24_000, 1_001)
            .expect("rate is valid")
            .time_at_frame(24_000)
            .expect("frame time fits"),
        MediaTime::from_nanos(1_001_000_000_000)
    );
    assert_eq!(
        FrameRate::new(2_000_000_000, 1)
            .expect("rate is valid")
            .time_at_frame(1)
            .expect("frame time fits"),
        MediaTime::ZERO
    );
    assert_eq!(
        FrameRate::new(2_000_000_000, 1)
            .expect("rate is valid")
            .time_at_frame(3)
            .expect("frame time fits"),
        MediaTime::from_nanos(2)
    );
}

#[test]
fn invalid_time_ratios_ranges_and_overflows_return_errors() {
    assert_eq!(
        MediaTime::from_signed_nanos(-1),
        Err(TimeError::NegativeTime)
    );
    assert_eq!(
        MediaTime::from_nanos(u64::MAX).checked_add(MediaTime::from_nanos(1)),
        Err(TimeError::Overflow)
    );
    assert_eq!(
        MediaTime::ZERO.checked_sub(MediaTime::from_nanos(1)),
        Err(TimeError::NegativeTime)
    );
    assert_eq!(FrameRate::new(0, 1), Err(TimeError::InvalidRatio));
    assert_eq!(TimeBase::new(1, 0), Err(TimeError::InvalidRatio));
    assert!(matches!(
        Clip::new(
            ClipId::new("bad-range").expect("test clip ID is valid"),
            MediaId::new("media").expect("test media ID is valid"),
            TrackId::new("track").expect("test track ID is valid"),
            MediaTime::ZERO,
            MediaTime::from_nanos(4),
            MediaTime::from_nanos(4),
            None
        ),
        Err(DomainError::InvalidSourceRange)
    ));
    assert!(matches!(
        LinearGain::new(f32::INFINITY),
        Err(DomainError::InvalidGain)
    ));
    assert!(matches!(
        Canvas::new(0, 1080),
        Err(DomainError::InvalidCanvas)
    ));

    let mut project = project();
    let media_id = add_media(&mut project);
    let track_id = add_video_track(&mut project, "video");
    let overflowing_clip = make_clip("overflow", &media_id, &track_id, u64::MAX, 0, 1);
    assert!(matches!(
        project.add_clip(&track_id, overflowing_clip),
        Err(DomainError::Time(TimeError::Overflow))
    ));
}

#[test]
fn vfr_raw_pts_and_time_bases_are_preserved_without_average_rate_rounding() {
    let time_base = TimeBase::new(1, 90_000).expect("time base is valid");
    let first = StreamPts::new(3_003, time_base);
    let second = StreamPts::new(6_007, time_base);

    assert_eq!(first.pts(), 3_003);
    assert_eq!(second.pts(), 6_007);
    assert_eq!(first.time_base(), time_base);
    assert_eq!(second.time_base(), time_base);
    assert_ne!(
        TimeBase::new(2, 180_000).expect("time base is valid"),
        time_base
    );
    assert_eq!(
        second
            .to_media_time()
            .expect("second PTS converts")
            .as_nanos()
            - first
                .to_media_time()
                .expect("first PTS converts")
                .as_nanos(),
        33_377_777
    );
    assert_eq!(StreamPts::new(-90_000, time_base).pts(), -90_000);
    assert_eq!(
        StreamPts::new(-90_000, time_base).to_media_time(),
        Err(TimeError::NegativeTime)
    );
    assert_eq!(
        StreamPts::new(
            -1,
            TimeBase::new(1, 2_000_000_000).expect("time base is valid")
        )
        .to_media_time(),
        Err(TimeError::NegativeTime)
    );
}

#[test]
fn json_round_trip_validates_schema_and_preserves_domain_values() {
    let mut project = project();
    let media_id = MediaId::new("media-json").expect("test media ID is valid");
    let mut asset =
        MediaAsset::new(media_id.clone(), "素材/clip.mp4").expect("UTF-8 path is accepted");
    let stream_time_base = TimeBase::new(1, 90_000).expect("time base is valid");
    asset.set_file_metadata(Some(1234), Some(1_700_000_000_000));
    asset.set_fingerprint(Some(Fingerprint {
        scheme: "sampled-v1".to_owned(),
        value: "abcd".to_owned(),
    }));
    asset.set_probe_result(Some(ProbeSummary {
        container_format: Some("mov,mp4".to_owned()),
        duration: Some(MediaTime::from_nanos(10_000_000_000)),
        streams: vec![
            StreamSummary {
                index: 0,
                time_base: Some(stream_time_base),
                start_pts: Some(17),
                duration: Some(MediaTime::from_nanos(10_000_000_000)),
                details: StreamDetails::Video(VideoStreamSummary {
                    codec_name: Some("h264".to_owned()),
                    width: Some(1920),
                    height: Some(1080),
                    pixel_format: Some("yuv420p".to_owned()),
                    average_frame_rate: Some(
                        FrameRate::new(30_000, 1_001).expect("frame rate is valid"),
                    ),
                    nominal_frame_rate: None,
                }),
            },
            StreamSummary {
                index: 1,
                time_base: None,
                start_pts: None,
                duration: None,
                details: StreamDetails::Audio(AudioStreamSummary {
                    codec_name: Some("aac".to_owned()),
                    sample_rate: Some(48_000),
                    channel_count: Some(2),
                    channel_layout: Some("stereo".to_owned()),
                }),
            },
        ],
    }));
    project
        .add_media_asset(asset)
        .expect("metadata-bearing asset can be added");
    let track_id = add_video_track(&mut project, "video-json");
    project
        .add_clip(
            &track_id,
            make_clip("clip-json", &media_id, &track_id, 0, 0, 5_000_000_000),
        )
        .expect("project with media and track can be serialized");

    let json = to_json(&project).expect("project serializes");
    assert!(json.contains("\"schema_version\": 1"));
    let restored = from_json(&json).expect("serialized project deserializes");
    assert_eq!(restored, project);

    let unsupported = json.replace("\"schema_version\": 1", "\"schema_version\": 2");
    assert!(matches!(
        from_json(&unsupported),
        Err(DomainError::UnsupportedSchemaVersion(2))
    ));
    let unknown_field = json.replacen(
        "\"name\": \"Test project\"",
        "\"name\": \"Test project\",\n  \"future_field\": true",
        1,
    );
    assert!(matches!(
        from_json(&unknown_field),
        Err(DomainError::Json(_))
    ));
    assert_eq!(restored.media_assets()[0].path(), "素材/clip.mp4");

    let unknown_media_id = MediaId::new("missing").expect("test media ID is valid");
    let orphan = make_clip("orphan", &unknown_media_id, &track_id, 0, 0, 1);
    assert!(matches!(
        project.add_clip(&track_id, orphan),
        Err(DomainError::MissingMediaAsset)
    ));

    let mut invalid_probe_asset = MediaAsset::new(
        MediaId::new("invalid-probe").expect("ID is valid"),
        "invalid.mp4",
    )
    .expect("media path is valid");
    invalid_probe_asset.set_probe_result(Some(ProbeSummary {
        container_format: None,
        duration: None,
        streams: vec![StreamSummary {
            index: 0,
            time_base: None,
            start_pts: Some(5),
            duration: None,
            details: StreamDetails::Other {
                codec_name: None,
                media_type: "data".to_owned(),
            },
        }],
    }));
    assert!(matches!(
        project.add_media_asset(invalid_probe_asset),
        Err(DomainError::InvalidProbeSummary)
    ));
}

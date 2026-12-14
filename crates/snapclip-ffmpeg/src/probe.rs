use std::{ffi::CString, path::Path};

use rsmpeg::{
    avcodec::{AVCodec, AVCodecParametersRef},
    avformat::AVFormatContextInput,
    avutil::{get_pix_fmt_name, get_sample_fmt_name, AVRational},
    error::RsmpegError,
    ffi,
};

use crate::{
    error::{ProbeError, ProbeErrorKind},
    metadata::{
        AudioInfo, DecoderAvailability, DisplayMatrix, MediaInfo, Rational, StreamInfo, StreamKind,
        VideoInfo,
    },
};

pub fn probe_path(path: &Path) -> Result<MediaInfo, ProbeError> {
    let path_text = path.to_str().ok_or_else(|| {
        ProbeError::new(
            ProbeErrorKind::PathNotUnicode,
            Some(path.to_path_buf()),
            "FFmpeg requires a Unicode-compatible path",
            None,
        )
    })?;
    let c_path = CString::new(path_text).map_err(|_| {
        ProbeError::new(
            ProbeErrorKind::PathContainsNul,
            Some(path.to_path_buf()),
            "path contains an interior NUL byte",
            None,
        )
    })?;

    let context =
        AVFormatContextInput::open(&c_path).map_err(|error| map_open_error(path, error))?;
    // The pinned rsmpeg wrapper constructs a slice even for zero streams. Rust requires a
    // non-null pointer for a zero-length slice, while FFmpeg represents an empty stream table as
    // null. Read only the live context's count and pointer here; the context owns both, they remain
    // valid until it is dropped, and the read is confined to this thread.
    let (stream_count, stream_table, input_format_pointer) = unsafe {
        let context_ptr = context.as_ptr();
        (
            (*context_ptr).nb_streams,
            (*context_ptr).streams,
            (*context_ptr).iformat,
        )
    };
    let stream_count = checked_stream_count(stream_count, stream_table, path)?;
    if input_format_pointer.is_null()
        || !(input_format_pointer as usize)
            .is_multiple_of(std::mem::align_of::<ffi::AVInputFormat>())
    {
        return Err(ProbeError::new(
            ProbeErrorKind::InvalidContainerMetadata,
            Some(path.to_path_buf()),
            "FFmpeg returned an invalid input format pointer",
            None,
        ));
    }

    // FFmpeg owns the table and every stream for the lifetime of this input context. The checked
    // count fits an isize-sized allocation, the table is aligned/non-null, and this read neither
    // mutates nor exports pointers and remains on the current thread.
    let stream_pointers = unsafe { std::slice::from_raw_parts(stream_table, stream_count) };
    for stream_pointer in stream_pointers {
        if stream_pointer.is_null()
            || !(*stream_pointer as usize).is_multiple_of(std::mem::align_of::<ffi::AVStream>())
        {
            return Err(ProbeError::new(
                ProbeErrorKind::InvalidStreamTable,
                Some(path.to_path_buf()),
                "FFmpeg returned a null or misaligned stream pointer",
                None,
            ));
        }

        // Each non-null stream pointer was returned in FFmpeg's owned table above. Its metadata
        // remains borrowed from the same live context on this thread; only the codec-parameter
        // pointer is inspected here, and it is rejected before rsmpeg can wrap it.
        let codec_parameters = unsafe { (**stream_pointer).codecpar };
        if codec_parameters.is_null()
            || !((codec_parameters as usize)
                .is_multiple_of(std::mem::align_of::<ffi::AVCodecParameters>()))
        {
            return Err(ProbeError::new(
                ProbeErrorKind::InvalidStreamTable,
                Some(path.to_path_buf()),
                "FFmpeg returned a stream without valid codec parameters",
                None,
            ));
        }
    }

    let streams = context.streams();

    let input_format = context.iformat();
    if input_format.name.is_null() {
        return Err(ProbeError::new(
            ProbeErrorKind::InvalidContainerMetadata,
            Some(path.to_path_buf()),
            "FFmpeg returned an input format without a name",
            None,
        ));
    }
    let format_long_name = (!input_format.long_name.is_null())
        .then(|| input_format.long_name().to_string_lossy().into_owned());
    let stream_info = streams
        .iter()
        .map(|stream| stream_info(stream, path))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(MediaInfo {
        format_name: input_format.name().to_string_lossy().into_owned(),
        format_long_name,
        start_time_microseconds: timestamp(context.start_time),
        duration_microseconds: duration(context.duration),
        bit_rate: positive_u64(context.bit_rate),
        streams: stream_info,
    })
}

fn map_open_error(path: &Path, error: RsmpegError) -> ProbeError {
    let (kind, message) = match &error {
        RsmpegError::OpenInputError(_) => (ProbeErrorKind::OpenInput, error.to_string()),
        RsmpegError::FindStreamInfoError(_) => (ProbeErrorKind::FindStreamInfo, error.to_string()),
        _ => (ProbeErrorKind::OpenInput, error.to_string()),
    };
    ProbeError::new(kind, Some(path.to_path_buf()), message, error.raw_error())
}

fn checked_stream_count(
    stream_count: u32,
    stream_table: *mut *mut ffi::AVStream,
    path: &Path,
) -> Result<usize, ProbeError> {
    if stream_count == 0 {
        return Err(ProbeError::new(
            ProbeErrorKind::NoStreams,
            Some(path.to_path_buf()),
            "container has no streams",
            None,
        ));
    }

    let stream_count = usize::try_from(stream_count).map_err(|_| {
        ProbeError::new(
            ProbeErrorKind::InvalidStreamTable,
            Some(path.to_path_buf()),
            "FFmpeg returned an invalid stream count",
            None,
        )
    })?;
    if stream_table.is_null()
        || !(stream_table as usize).is_multiple_of(std::mem::align_of::<*mut ffi::AVStream>())
        || stream_count
            .checked_mul(std::mem::size_of::<*mut ffi::AVStream>())
            .is_none_or(|bytes| bytes > isize::MAX as usize)
    {
        return Err(ProbeError::new(
            ProbeErrorKind::InvalidStreamTable,
            Some(path.to_path_buf()),
            "FFmpeg returned an invalid stream table pointer or length",
            None,
        ));
    }

    Ok(stream_count)
}

fn stream_info(
    stream: &rsmpeg::avformat::AVStreamRef<'_>,
    path: &Path,
) -> Result<StreamInfo, ProbeError> {
    let parameters = stream.codecpar();
    let media_type = parameters.codec_type();
    let kind = if media_type.is_video() {
        StreamKind::Video
    } else if media_type.is_audio() {
        StreamKind::Audio
    } else if media_type.is_subtitle() {
        StreamKind::Subtitle
    } else if media_type.is_data() {
        StreamKind::Data
    } else if media_type.is_attachment() {
        StreamKind::Attachment
    } else {
        StreamKind::Unknown
    };

    let decoder = if media_type.is_video() || media_type.is_audio() {
        match AVCodec::find_decoder(parameters.codec_id) {
            Some(codec) if !codec.name.is_null() => DecoderAvailability::Available {
                name: codec.name().to_string_lossy().into_owned(),
            },
            Some(_) => DecoderAvailability::Available {
                name: codec_name(parameters.codec_id),
            },
            None => DecoderAvailability::Unavailable {
                codec_name: codec_name(parameters.codec_id),
            },
        }
    } else {
        DecoderAvailability::NotApplicable
    };
    let codec_name = codec_name(parameters.codec_id);
    let video = media_type
        .is_video()
        .then(|| video_info(stream, &parameters));
    let audio = media_type.is_audio().then(|| audio_info(&parameters));

    let index = usize::try_from(stream.index).map_err(|_| {
        ProbeError::new(
            ProbeErrorKind::InvalidStreamMetadata,
            Some(path.to_path_buf()),
            "FFmpeg returned a negative stream index",
            None,
        )
    })?;

    Ok(StreamInfo {
        index,
        kind,
        codec_name,
        decoder,
        time_base: rational(stream.time_base),
        start_pts: timestamp(stream.start_time),
        duration_pts: duration(stream.duration),
        bit_rate: positive_u64(parameters.bit_rate),
        video,
        audio,
    })
}

fn video_info(
    stream: &rsmpeg::avformat::AVStreamRef<'_>,
    parameters: &AVCodecParametersRef<'_>,
) -> VideoInfo {
    let sample_aspect_ratio =
        rational(stream.sample_aspect_ratio).or_else(|| rational(parameters.sample_aspect_ratio));
    let width = positive_u32(parameters.width);
    let height = positive_u32(parameters.height);
    let display_aspect_ratio = display_aspect_ratio(width, height, sample_aspect_ratio);

    VideoInfo {
        width,
        height,
        pixel_format: get_pix_fmt_name(parameters.format as ffi::AVPixelFormat)
            .map(|name| name.to_string_lossy().into_owned()),
        sample_aspect_ratio,
        display_aspect_ratio,
        average_frame_rate: rational(stream.avg_frame_rate),
        real_frame_rate: rational(stream.r_frame_rate),
        display_matrix: display_matrix(parameters),
    }
}

fn audio_info(parameters: &AVCodecParametersRef<'_>) -> AudioInfo {
    let channel_layout = parameters.ch_layout();
    AudioInfo {
        sample_rate: positive_u32(parameters.sample_rate),
        channel_count: u16::try_from(channel_layout.nb_channels)
            .ok()
            .filter(|channels| *channels > 0),
        channel_layout: channel_layout
            .describe()
            .ok()
            .map(|description| description.to_string_lossy().into_owned()),
        sample_format: get_sample_fmt_name(parameters.format as ffi::AVSampleFormat)
            .map(|name| name.to_string_lossy().into_owned()),
    }
}

fn display_matrix(parameters: &AVCodecParametersRef<'_>) -> Option<DisplayMatrix> {
    let side_data_count = usize::try_from(parameters.nb_coded_side_data).ok()?;
    let side_data = parameters.coded_side_data;
    if side_data_count == 0 || side_data.is_null() {
        return None;
    }
    let side_data_bytes =
        side_data_count.checked_mul(std::mem::size_of::<ffi::AVPacketSideData>())?;
    if side_data_bytes > isize::MAX as usize
        || !(side_data as usize).is_multiple_of(std::mem::align_of::<ffi::AVPacketSideData>())
    {
        return None;
    }

    // FFmpeg owns this side-data array for the lifetime of the input context. The array length
    // comes from codec parameters, its contents remain immutable during this read, and the borrowed
    // pointer is copied before the context is dropped; no pointer escapes or crosses threads.
    let entries = unsafe { std::slice::from_raw_parts(side_data, side_data_count) };
    let entry = entries
        .iter()
        .find(|entry| entry.type_ == ffi::AV_PKT_DATA_DISPLAYMATRIX)?;
    if entry.data.is_null() || entry.size < 9 * std::mem::size_of::<i32>() {
        return None;
    }

    // FFmpeg documents display-matrix side data as nine native-endian int32 values. The reported
    // byte length was checked above; the data is FFmpeg-owned and remains valid under the same
    // context lifetime and single-threaded read as the side-data array.
    let values = unsafe {
        let mut matrix = [0_i32; 9];
        for (index, value) in matrix.iter_mut().enumerate() {
            let address = entry
                .data
                .add(index * std::mem::size_of::<i32>())
                .cast::<i32>();
            *value = std::ptr::read_unaligned(address);
        }
        matrix
    };

    // The local fixed-size array is valid for this synchronous FFmpeg call; the function only
    // reads nine matrix elements, retains no pointer, and executes on the current thread.
    let rotation_degrees = unsafe { ffi::av_display_rotation_get(values.as_ptr()) };
    rotation_degrees.is_finite().then_some(DisplayMatrix {
        values,
        rotation_degrees,
    })
}

fn codec_name(codec_id: ffi::AVCodecID) -> String {
    // avcodec_get_name returns FFmpeg-owned static, NUL-terminated storage for any codec id.
    // The pointer is copied immediately, is not freed or retained, and this read-only function is
    // safe to call on the current thread.
    let name = unsafe { ffi::avcodec_get_name(codec_id) };
    if name.is_null() {
        return "unknown_codec".to_owned();
    }
    // SAFETY: the FFmpeg API returns a valid NUL-terminated static name for the supplied codec id.
    // The CStr is used only while copying into an owned String, with no pointer escape or sharing.
    unsafe { std::ffi::CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned()
}

fn rational(value: AVRational) -> Option<Rational> {
    Rational::from_parts(i64::from(value.num), i64::from(value.den))
}

fn display_aspect_ratio(
    width: Option<u32>,
    height: Option<u32>,
    sample_aspect_ratio: Option<Rational>,
) -> Option<Rational> {
    let width = i64::from(width?);
    let height = i64::from(height?);
    let sample_aspect_ratio = sample_aspect_ratio?;
    if width <= 0
        || height <= 0
        || sample_aspect_ratio.numerator() <= 0
        || sample_aspect_ratio.denominator() <= 0
    {
        return None;
    }
    let numerator = width.checked_mul(sample_aspect_ratio.numerator())?;
    let denominator = height.checked_mul(sample_aspect_ratio.denominator())?;
    let divisor = gcd(numerator, denominator);
    Rational::from_parts(numerator / divisor, denominator / divisor)
}

fn gcd(mut left: i64, mut right: i64) -> i64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn timestamp(value: i64) -> Option<i64> {
    (value != ffi::AV_NOPTS_VALUE).then_some(value)
}

fn duration(value: i64) -> Option<i64> {
    (value != ffi::AV_NOPTS_VALUE && value >= 0).then_some(value)
}

fn positive_u32(value: i32) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value > 0)
}

fn positive_u64(value: i64) -> Option<u64> {
    u64::try_from(value).ok().filter(|value| *value > 0)
}

#[cfg(test)]
mod tests {
    use super::{checked_stream_count, display_aspect_ratio, duration, rational, Rational};
    use crate::error::ProbeErrorKind;
    use rsmpeg::avutil::AVRational;
    use std::{path::Path, ptr};

    #[test]
    fn stream_table_guard_rejects_empty_and_null_tables() {
        assert_eq!(
            checked_stream_count(0, ptr::null_mut(), Path::new("empty.mkv"))
                .expect_err("empty streams must be rejected")
                .kind(),
            &ProbeErrorKind::NoStreams
        );
        assert_eq!(
            checked_stream_count(1, ptr::null_mut(), Path::new("invalid.mkv"))
                .expect_err("nonempty stream count requires a table")
                .kind(),
            &ProbeErrorKind::InvalidStreamTable
        );
    }

    #[test]
    fn display_aspect_ratio_combines_dimensions_and_sample_ratio() {
        assert_eq!(
            display_aspect_ratio(
                Some(720),
                Some(576),
                Some(Rational::from_parts(16, 15).expect("nonzero denominator"))
            ),
            Some(Rational::from_parts(4, 3).expect("nonzero denominator"))
        );
    }

    #[test]
    fn invalid_or_unknown_rationals_are_not_reported() {
        assert_eq!(rational(AVRational { num: 25, den: 0 }), None);
        assert_eq!(display_aspect_ratio(Some(1920), Some(1080), None), None);
        assert_eq!(duration(-1), None);
    }
}

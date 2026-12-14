mod audio;
mod video;

pub use audio::{AudioDecoder, AudioDecoderConfig};
pub use video::VideoDecoder;

use std::{
    ffi::CString,
    path::Path,
    ptr::{self, NonNull},
};

use rsmpeg::{
    avcodec::{AVCodec, AVCodecContext, AVPacket},
    avformat::AVFormatContextInput,
    avutil::AVRational,
    error::RsmpegError,
    ffi,
};

use crate::{
    error::{DecodeError, DecodeErrorKind},
    metadata::Rational,
};

const MAX_INPUT_WIDTH: u32 = 8_192;
const MAX_INPUT_HEIGHT: u32 = 8_192;
const MAX_INPUT_PIXELS: u64 = 33_177_600;
pub(crate) const MAX_INPUT_AUDIO_FRAME_SAMPLES: i64 = 131_072;
pub(crate) const MAX_INPUT_CHANNELS: i32 = 64;

#[derive(Clone, Copy)]
pub(crate) enum MediaKind {
    Video,
    Audio,
}

pub(crate) struct DecoderCore {
    input: AVFormatContextInput,
    codec: AVCodecContext,
    path: std::path::PathBuf,
    stream_index: usize,
    stream_count: usize,
    time_base: Rational,
    source_sample_rate: Option<u32>,
    packet_pending: Option<AVPacket>,
    demux_eof: bool,
    flush_sent: bool,
    decoder_eof: bool,
}

impl DecoderCore {
    pub(crate) fn open(
        path: &Path,
        stream_index: usize,
        kind: MediaKind,
    ) -> Result<Self, DecodeError> {
        let path_text = path.to_str().ok_or_else(|| {
            DecodeError::new(
                DecodeErrorKind::PathNotUnicode,
                Some(path.to_path_buf()),
                "FFmpeg requires a Unicode-compatible path",
                None,
            )
        })?;
        let c_path = CString::new(path_text).map_err(|_| {
            DecodeError::new(
                DecodeErrorKind::PathContainsNul,
                Some(path.to_path_buf()),
                "path contains an interior NUL byte",
                None,
            )
        })?;

        let mut input = open_input(path, &c_path)?;
        let stream_count = checked_stream_table(&input, path)?;
        if stream_index >= stream_count {
            return Err(DecodeError::new(
                DecodeErrorKind::InvalidStreamIndex,
                Some(path.to_path_buf()),
                format!("stream index {stream_index} is out of range"),
                None,
            ));
        }

        prepare_stream_info(&mut input, stream_count, path)?;
        let stream_count = checked_stream_table(&input, path)?;
        if stream_index >= stream_count {
            return Err(DecodeError::new(
                DecodeErrorKind::InvalidStreamIndex,
                Some(path.to_path_buf()),
                format!("stream index {stream_index} is out of range"),
                None,
            ));
        }

        // The stream table was validated against this live format context, including every
        // non-null aligned entry and its checked length. The returned stream borrow cannot
        // outlive `input`, and it is only read on the decoder's current thread.
        let streams = input.streams();
        let stream = &streams[stream_index];
        let parameters = stream.codecpar();
        let media_type = parameters.codec_type();
        let expected_kind = match kind {
            MediaKind::Video => media_type.is_video(),
            MediaKind::Audio => media_type.is_audio(),
        };
        if !expected_kind {
            return Err(DecodeError::new(
                DecodeErrorKind::WrongStreamKind,
                Some(path.to_path_buf()),
                "selected stream has a different media kind",
                None,
            ));
        }

        let raw_time_base = stream.time_base;
        if raw_time_base.num <= 0 || raw_time_base.den <= 0 {
            return Err(DecodeError::new(
                DecodeErrorKind::InvalidMetadata,
                Some(path.to_path_buf()),
                "selected stream has an invalid time base",
                None,
            ));
        }
        let time_base =
            Rational::from_parts(i64::from(raw_time_base.num), i64::from(raw_time_base.den))
                .ok_or_else(|| {
                    DecodeError::new(
                        DecodeErrorKind::InvalidMetadata,
                        Some(path.to_path_buf()),
                        "selected stream has an invalid time base",
                        None,
                    )
                })?;
        let source_sample_rate = u32::try_from(parameters.sample_rate)
            .ok()
            .filter(|rate| *rate > 0);

        if matches!(kind, MediaKind::Video) {
            validate_input_dimensions(parameters.width, parameters.height, path)?;
        } else {
            validate_input_channels(parameters.ch_layout().nb_channels, path)?;
        }

        let decoder = AVCodec::find_decoder(parameters.codec_id).ok_or_else(|| {
            DecodeError::new(
                DecodeErrorKind::DecoderUnavailable,
                Some(path.to_path_buf()),
                format!("no decoder is available for stream {stream_index}"),
                None,
            )
        })?;
        let mut codec = AVCodecContext::new(&decoder);
        codec
            .apply_codecpar(&parameters)
            .map_err(|error| map_error(path, DecodeErrorKind::Decoder, error))?;
        codec.set_pkt_timebase(AVRational {
            num: raw_time_base.num,
            den: raw_time_base.den,
        });

        if matches!(kind, MediaKind::Video) {
            // SAFETY: `codec` owns a live AVCodecContext allocated by rsmpeg. FFmpeg documents
            // `max_pixels` as a decoder AVOption; setting it before `open` bounds decoder frame
            // allocation. The context remains owned here and is not shared with another thread.
            let result = unsafe {
                ffi::av_opt_set_int(
                    codec.as_mut_ptr().cast(),
                    c"max_pixels".as_ptr(),
                    MAX_INPUT_PIXELS as i64,
                    0,
                )
            };
            if result < 0 {
                return Err(DecodeError::new(
                    DecodeErrorKind::InvalidOutputConfig,
                    Some(path.to_path_buf()),
                    "FFmpeg rejected the configured max_pixels decoder limit",
                    Some(result),
                ));
            }
        } else {
            // SAFETY: `codec` owns a live AVCodecContext allocated by rsmpeg. FFmpeg documents
            // `max_samples` as a decoder AVOption; the limit bounds an input audio frame to at
            // most 64 MiB for 64 channels of 64-bit samples, before the decoder opens.
            let result = unsafe {
                ffi::av_opt_set_int(
                    codec.as_mut_ptr().cast(),
                    c"max_samples".as_ptr(),
                    MAX_INPUT_AUDIO_FRAME_SAMPLES,
                    0,
                )
            };
            if result < 0 {
                return Err(DecodeError::new(
                    DecodeErrorKind::InvalidOutputConfig,
                    Some(path.to_path_buf()),
                    "FFmpeg rejected the configured max_samples decoder limit",
                    Some(result),
                ));
            }
        }

        codec
            .open(None)
            .map_err(|error| map_error(path, DecodeErrorKind::Decoder, error))?;
        drop(parameters);

        Ok(Self {
            input,
            codec,
            path: path.to_path_buf(),
            stream_index,
            stream_count,
            time_base,
            source_sample_rate,
            packet_pending: None,
            demux_eof: false,
            flush_sent: false,
            decoder_eof: false,
        })
    }

    pub(crate) fn time_base(&self) -> Rational {
        self.time_base
    }

    pub(crate) fn source_sample_rate(&self) -> Option<u32> {
        self.source_sample_rate
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn error(
        &self,
        kind: DecodeErrorKind,
        message: impl Into<String>,
        ffmpeg_error_code: Option<i32>,
    ) -> DecodeError {
        DecodeError::new(kind, Some(self.path.clone()), message, ffmpeg_error_code)
    }

    pub(crate) fn next_frame(&mut self) -> Result<Option<rsmpeg::avutil::AVFrame>, DecodeError> {
        if self.decoder_eof {
            return Ok(None);
        }

        loop {
            match self.codec.receive_frame() {
                Ok(frame) => return Ok(Some(frame)),
                Err(RsmpegError::DecoderFlushedError) => {
                    self.decoder_eof = true;
                    return Ok(None);
                }
                Err(RsmpegError::DecoderDrainError) => {}
                Err(error) => {
                    return Err(map_error(&self.path, DecodeErrorKind::Decoder, error));
                }
            }

            if let Some(packet) = self.packet_pending.take() {
                match self.codec.send_packet(Some(&packet)) {
                    Ok(()) => continue,
                    Err(RsmpegError::DecoderFullError) => {
                        self.packet_pending = Some(packet);
                        return Err(DecodeError::new(
                            DecodeErrorKind::NoProgress,
                            Some(self.path.clone()),
                            "decoder reported EAGAIN while both sending and receiving",
                            None,
                        ));
                    }
                    Err(error) => {
                        return Err(map_error(&self.path, DecodeErrorKind::Decoder, error));
                    }
                }
            }

            if self.demux_eof {
                if self.flush_sent {
                    return Err(DecodeError::new(
                        DecodeErrorKind::NoProgress,
                        Some(self.path.clone()),
                        "decoder requested input after the flush packet was accepted",
                        None,
                    ));
                }
                match self.codec.send_packet(None) {
                    Ok(()) => {
                        self.flush_sent = true;
                        continue;
                    }
                    Err(RsmpegError::DecoderFullError) => {
                        return Err(DecodeError::new(
                            DecodeErrorKind::NoProgress,
                            Some(self.path.clone()),
                            "decoder rejected its flush packet after requesting input",
                            None,
                        ));
                    }
                    Err(RsmpegError::DecoderFlushedError) => {
                        self.flush_sent = true;
                        self.decoder_eof = true;
                        return Ok(None);
                    }
                    Err(error) => {
                        return Err(map_error(&self.path, DecodeErrorKind::Decoder, error));
                    }
                }
            }

            let packet = loop {
                match self.input.read_packet() {
                    Ok(Some(packet)) => {
                        let packet_stream = usize::try_from(packet.stream_index).map_err(|_| {
                            DecodeError::new(
                                DecodeErrorKind::Demux,
                                Some(self.path.clone()),
                                "FFmpeg returned a packet with a negative stream index",
                                None,
                            )
                        })?;
                        if packet_stream >= self.stream_count {
                            return Err(DecodeError::new(
                                DecodeErrorKind::Demux,
                                Some(self.path.clone()),
                                "FFmpeg returned a packet with an out-of-range stream index",
                                None,
                            ));
                        }
                        if packet_stream == self.stream_index {
                            break Some(packet);
                        }
                    }
                    Ok(None) => break None,
                    Err(error) => {
                        return Err(map_error(&self.path, DecodeErrorKind::Demux, error));
                    }
                }
            };

            match packet {
                Some(packet) => match self.codec.send_packet(Some(&packet)) {
                    Ok(()) => continue,
                    Err(RsmpegError::DecoderFullError) => {
                        self.packet_pending = Some(packet);
                        return Err(DecodeError::new(
                            DecodeErrorKind::NoProgress,
                            Some(self.path.clone()),
                            "decoder reported EAGAIN while both sending and receiving",
                            None,
                        ));
                    }
                    Err(error) => {
                        return Err(map_error(&self.path, DecodeErrorKind::Decoder, error));
                    }
                },
                None => self.demux_eof = true,
            }
        }
    }
}

fn checked_stream_table(input: &AVFormatContextInput, path: &Path) -> Result<usize, DecodeError> {
    // SAFETY: `input` owns its AVFormatContext. These scalar fields are read while that owner is
    // alive on the current thread; neither pointer is retained beyond the validation call.
    let (count, table) = unsafe {
        let context = input.as_ptr();
        ((*context).nb_streams, (*context).streams)
    };
    if count == 0 {
        return Err(DecodeError::new(
            DecodeErrorKind::NoStreams,
            Some(path.to_path_buf()),
            "container has no streams",
            None,
        ));
    }
    let count = usize::try_from(count).map_err(|_| {
        DecodeError::new(
            DecodeErrorKind::InvalidStreamTable,
            Some(path.to_path_buf()),
            "FFmpeg returned an invalid stream count",
            None,
        )
    })?;
    if table.is_null()
        || !(table as usize).is_multiple_of(std::mem::align_of::<*mut ffi::AVStream>())
        || count
            .checked_mul(std::mem::size_of::<*mut ffi::AVStream>())
            .is_none_or(|bytes| bytes > isize::MAX as usize)
    {
        return Err(DecodeError::new(
            DecodeErrorKind::InvalidStreamTable,
            Some(path.to_path_buf()),
            "FFmpeg returned an invalid stream table pointer or length",
            None,
        ));
    }

    // SAFETY: the table is non-null/aligned and its checked length fits an isize. The format
    // context owns every entry and remains live throughout this read on the current thread.
    let entries = unsafe { std::slice::from_raw_parts(table, count) };
    for entry in entries {
        if entry.is_null()
            || !(*entry as usize).is_multiple_of(std::mem::align_of::<ffi::AVStream>())
        {
            return Err(DecodeError::new(
                DecodeErrorKind::InvalidStreamTable,
                Some(path.to_path_buf()),
                "FFmpeg returned a null or misaligned stream pointer",
                None,
            ));
        }
        // SAFETY: this entry was validated non-null/aligned and is owned by the live input
        // context. Its codec-parameter pointer is inspected only during that context lifetime.
        let codec_parameters = unsafe { (**entry).codecpar };
        if codec_parameters.is_null()
            || !(codec_parameters as usize)
                .is_multiple_of(std::mem::align_of::<ffi::AVCodecParameters>())
        {
            return Err(DecodeError::new(
                DecodeErrorKind::InvalidStreamTable,
                Some(path.to_path_buf()),
                "FFmpeg returned a stream without valid codec parameters",
                None,
            ));
        }
    }
    Ok(count)
}

fn open_input(path: &Path, c_path: &std::ffi::CStr) -> Result<AVFormatContextInput, DecodeError> {
    let mut raw_context = ptr::null_mut();
    // SAFETY: `c_path` is NUL-terminated and remains alive for the call. FFmpeg initializes or
    // frees `raw_context` according to its documented contract; a successful non-null context is
    // immediately placed in the owning rsmpeg wrapper below and remains on this thread.
    let result = unsafe {
        ffi::avformat_open_input(
            &mut raw_context,
            c_path.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
        )
    };
    if result < 0 {
        if !raw_context.is_null() {
            // SAFETY: FFmpeg returned this context pointer during the failed open call; closing
            // it here follows the API contract and prevents a partial-open resource leak.
            unsafe { ffi::avformat_close_input(&mut raw_context) };
        }
        return Err(map_error(
            path,
            DecodeErrorKind::OpenInput,
            RsmpegError::OpenInputError(result),
        ));
    }
    let raw_context = NonNull::new(raw_context).ok_or_else(|| {
        DecodeError::new(
            DecodeErrorKind::OpenInput,
            Some(path.to_path_buf()),
            "FFmpeg succeeded without returning an input context",
            None,
        )
    })?;
    // SAFETY: `avformat_open_input` returned a live, owned input context. This wrapper's Drop
    // calls `avformat_close_input`, and no other owner retains the pointer.
    Ok(unsafe { AVFormatContextInput::from_raw(raw_context) })
}

fn prepare_stream_info(
    input: &mut AVFormatContextInput,
    stream_count: usize,
    path: &Path,
) -> Result<(), DecodeError> {
    let mut options = Vec::new();
    options.try_reserve_exact(stream_count).map_err(|error| {
        DecodeError::new(
            DecodeErrorKind::AllocationFailed,
            Some(path.to_path_buf()),
            format!("could not allocate bounded per-stream options: {error}"),
            None,
        )
    })?;
    options.resize_with(stream_count, ptr::null_mut);
    let mut options = CodecOptionsGuard(options);

    // The stream table was checked before this read. Each borrow is confined to the live input
    // context, and all stream codec parameters are inspected before invoking FFmpeg's probe.
    for (index, stream) in input.streams().iter().enumerate() {
        let parameters = stream.codecpar();
        if parameters.codec_type().is_video() {
            validate_known_input_dimensions(parameters.width, parameters.height, path)?;
            // SAFETY: `options[index]` is an owned null dictionary pointer. FFmpeg copies the key
            // and value on success; the options guard frees this dictionary after stream probing.
            let result = unsafe {
                ffi::av_dict_set_int(
                    &mut options.0[index],
                    c"max_pixels".as_ptr(),
                    MAX_INPUT_PIXELS as i64,
                    0,
                )
            };
            if result < 0 {
                return Err(DecodeError::new(
                    DecodeErrorKind::AllocationFailed,
                    Some(path.to_path_buf()),
                    "could not configure the FFmpeg stream-probe pixel limit",
                    Some(result),
                ));
            }
        } else if parameters.codec_type().is_audio() {
            validate_input_channels(parameters.ch_layout().nb_channels, path)?;
            // SAFETY: `options[index]` is an owned null dictionary pointer. FFmpeg copies the key
            // and value on success; the options guard frees this dictionary after stream probing.
            let result = unsafe {
                ffi::av_dict_set_int(
                    &mut options.0[index],
                    c"max_samples".as_ptr(),
                    MAX_INPUT_AUDIO_FRAME_SAMPLES,
                    0,
                )
            };
            if result < 0 {
                return Err(DecodeError::new(
                    DecodeErrorKind::AllocationFailed,
                    Some(path.to_path_buf()),
                    "could not configure the FFmpeg stream-probe sample limit",
                    Some(result),
                ));
            }
        }
    }

    // SAFETY: the live context owns the checked stream table, and `options` contains one valid
    // dictionary pointer per stream as required by avformat_find_stream_info. The guard keeps all
    // dictionary allocations alive through the call and frees unconsumed options afterward.
    let result =
        unsafe { ffi::avformat_find_stream_info(input.as_mut_ptr(), options.0.as_mut_ptr()) };
    if result < 0 {
        return Err(DecodeError::new(
            DecodeErrorKind::Demux,
            Some(path.to_path_buf()),
            "FFmpeg could not determine stream information",
            Some(result),
        ));
    }
    Ok(())
}

struct CodecOptionsGuard(Vec<*mut ffi::AVDictionary>);

impl Drop for CodecOptionsGuard {
    fn drop(&mut self) {
        for option in &mut self.0 {
            // SAFETY: each pointer is owned by this guard and is either null or the remaining
            // dictionary returned by avformat_find_stream_info. FFmpeg's API frees and nulls it.
            unsafe { ffi::av_dict_free(option) };
        }
    }
}

fn validate_input_dimensions(width: i32, height: i32, path: &Path) -> Result<(), DecodeError> {
    let width = u32::try_from(width).ok().filter(|value| *value > 0);
    let height = u32::try_from(height).ok().filter(|value| *value > 0);
    let (Some(width), Some(height)) = (width, height) else {
        return Err(DecodeError::new(
            DecodeErrorKind::InvalidMetadata,
            Some(path.to_path_buf()),
            "video stream has invalid coded dimensions",
            None,
        ));
    };
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| {
            DecodeError::new(
                DecodeErrorKind::BufferSizeOverflow,
                Some(path.to_path_buf()),
                "video dimensions overflow the pixel count",
                None,
            )
        })?;
    if width > MAX_INPUT_WIDTH || height > MAX_INPUT_HEIGHT || pixels > MAX_INPUT_PIXELS {
        return Err(DecodeError::new(
            DecodeErrorKind::InputLimitExceeded,
            Some(path.to_path_buf()),
            format!("coded dimensions {width}x{height} exceed decoder safety limits"),
            None,
        ));
    }
    Ok(())
}

fn validate_known_input_dimensions(
    width: i32,
    height: i32,
    path: &Path,
) -> Result<(), DecodeError> {
    if width > 0 && u32::try_from(width).is_ok_and(|value| value > MAX_INPUT_WIDTH)
        || height > 0 && u32::try_from(height).is_ok_and(|value| value > MAX_INPUT_HEIGHT)
    {
        return Err(DecodeError::new(
            DecodeErrorKind::InputLimitExceeded,
            Some(path.to_path_buf()),
            "video stream dimensions exceed decoder safety limits before stream probing",
            None,
        ));
    }
    if width > 0 && height > 0 {
        validate_input_dimensions(width, height, path)?;
    }
    Ok(())
}

fn validate_input_channels(channels: i32, path: &Path) -> Result<(), DecodeError> {
    if channels > MAX_INPUT_CHANNELS {
        return Err(DecodeError::new(
            DecodeErrorKind::InputLimitExceeded,
            Some(path.to_path_buf()),
            format!("audio stream channel count {channels} exceeds the 64-channel limit"),
            None,
        ));
    }
    if channels < 0 {
        return Err(DecodeError::new(
            DecodeErrorKind::InvalidAudioLayout,
            Some(path.to_path_buf()),
            "audio stream has a negative channel count",
            None,
        ));
    }
    Ok(())
}

fn map_error(path: &Path, kind: DecodeErrorKind, error: RsmpegError) -> DecodeError {
    DecodeError::new(
        kind,
        Some(path.to_path_buf()),
        error.to_string(),
        error.raw_error(),
    )
}

pub(crate) fn timestamp(pts: i64, time_base: Rational) -> Option<crate::metadata::StreamTimestamp> {
    (pts != ffi::AV_NOPTS_VALUE).then(|| crate::metadata::StreamTimestamp::new(pts, time_base))
}

#[cfg(test)]
mod tests {
    use super::{validate_input_channels, validate_input_dimensions};
    use crate::error::DecodeErrorKind;
    use std::path::Path;

    #[test]
    fn input_dimension_limit_checks_each_axis_and_total_pixels() {
        assert!(validate_input_dimensions(8_192, 4_050, Path::new("fixture")).is_ok());
        assert_eq!(
            validate_input_dimensions(8_192, 4_051, Path::new("fixture"))
                .expect_err("pixel cap should be enforced")
                .kind(),
            &DecodeErrorKind::InputLimitExceeded
        );
        assert_eq!(
            validate_input_dimensions(8_193, 1, Path::new("fixture"))
                .expect_err("width cap should be enforced")
                .kind(),
            &DecodeErrorKind::InputLimitExceeded
        );
        assert_eq!(
            validate_input_dimensions(0, 100, Path::new("fixture"))
                .expect_err("zero dimensions should be rejected")
                .kind(),
            &DecodeErrorKind::InvalidMetadata
        );
    }

    #[test]
    fn input_channel_limit_rejects_negative_and_excessive_values() {
        assert!(validate_input_channels(6, Path::new("fixture")).is_ok());
        assert!(validate_input_channels(0, Path::new("fixture")).is_ok());
        assert_eq!(
            validate_input_channels(65, Path::new("fixture"))
                .expect_err("channel cap should be enforced")
                .kind(),
            &DecodeErrorKind::InputLimitExceeded
        );
        assert_eq!(
            validate_input_channels(-1, Path::new("fixture"))
                .expect_err("negative channel count should be rejected")
                .kind(),
            &DecodeErrorKind::InvalidAudioLayout
        );
    }
}

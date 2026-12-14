use std::path::Path;

use rsmpeg::{avutil::AVChannelLayout, ffi, swresample::SwrContext};

use super::{timestamp, DecoderCore, MediaKind, MAX_INPUT_AUDIO_FRAME_SAMPLES, MAX_INPUT_CHANNELS};
use crate::{
    error::{DecodeError, DecodeErrorKind},
    metadata::{AudioChunk, OutputChannelLayout, StreamTimestamp},
};

const MAX_CHUNK_DURATION_MILLIS: u32 = 100;
const MAX_CHUNK_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioDecoderConfig {
    pub output_sample_rate: Option<u32>,
    pub output_channel_layout: OutputChannelLayout,
}

impl Default for AudioDecoderConfig {
    fn default() -> Self {
        Self {
            output_sample_rate: None,
            output_channel_layout: OutputChannelLayout::Stereo,
        }
    }
}

pub struct AudioDecoder {
    core: DecoderCore,
    output_sample_rate: u32,
    output_channels: u16,
    resampler: Option<SwrContext>,
    source_format: Option<(i32, i32, i32, String)>,
    decoder_eof: bool,
    resampler_eof: bool,
    timestamp_cursor: Option<TimestampCursor>,
}

impl AudioDecoder {
    pub fn open(
        path: &Path,
        stream_index: usize,
        config: AudioDecoderConfig,
    ) -> Result<Self, DecodeError> {
        let core = DecoderCore::open(path, stream_index, MediaKind::Audio)?;
        let output_sample_rate = match config.output_sample_rate {
            Some(rate) => rate,
            None => core.source_sample_rate().ok_or_else(|| {
                core.error(
                    DecodeErrorKind::InvalidMetadata,
                    "audio stream has no valid sample rate",
                    None,
                )
            })?,
        };
        if output_sample_rate == 0 || i32::try_from(output_sample_rate).is_err() {
            return Err(core.error(
                DecodeErrorKind::InvalidOutputConfig,
                "output sample rate must be a positive FFmpeg-supported integer",
                None,
            ));
        }
        Ok(Self {
            core,
            output_sample_rate,
            output_channels: config.output_channel_layout.channel_count(),
            resampler: None,
            source_format: None,
            decoder_eof: false,
            resampler_eof: false,
            timestamp_cursor: None,
        })
    }

    pub fn next_chunk(&mut self) -> Result<Option<AudioChunk>, DecodeError> {
        loop {
            if !self.decoder_eof {
                match self.core.next_frame()? {
                    Some(frame) => {
                        let timestamp = timestamp(frame.pts, self.core.time_base());
                        if self.timestamp_cursor.is_none() {
                            self.timestamp_cursor = timestamp.map(TimestampCursor::new);
                        }
                        self.configure_resampler(&frame)?;
                        let chunk = self.convert_frame(&frame)?;
                        if let Some(chunk) = chunk {
                            return Ok(Some(chunk));
                        }
                        continue;
                    }
                    None => self.decoder_eof = true,
                }
            }

            if self.resampler_eof {
                return Ok(None);
            }
            if self.resampler.is_none() {
                self.resampler_eof = true;
                return Ok(None);
            }
            let capacity = self.max_chunk_sample_frames()?;
            let mut samples = self.allocate_output(capacity)?;
            let resampler = self.resampler.as_mut().ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::Conversion,
                    "audio resampler disappeared before flush",
                    None,
                )
            })?;
            let mut output_planes = [samples.as_mut_ptr().cast::<u8>()];
            // SAFETY: the output vector has checked capacity for `capacity * channels` f32
            // values, and a null input with zero samples is the documented swresample drain
            // operation. The context is uniquely owned by this decoder and remains on this thread.
            let written = unsafe {
                resampler.convert(
                    output_planes.as_mut_ptr(),
                    capacity as i32,
                    std::ptr::null(),
                    0,
                )
            }
            .map_err(|error| {
                self.core.error(
                    DecodeErrorKind::Conversion,
                    error.to_string(),
                    error.raw_error(),
                )
            })?;
            if written < 0 || written as usize > capacity {
                return Err(self.core.error(
                    DecodeErrorKind::Conversion,
                    "resampler returned an invalid drain sample count",
                    None,
                ));
            }
            if written == 0 {
                self.resampler_eof = true;
                return Ok(None);
            }
            let sample_frames = written as usize;
            samples.truncate(sample_frames * usize::from(self.output_channels));
            let timestamp = self.take_timestamp(sample_frames)?;
            return Ok(Some(AudioChunk::new(
                timestamp,
                self.output_sample_rate,
                self.output_channels,
                sample_frames,
                samples,
            )));
        }
    }

    fn configure_resampler(&mut self, frame: &rsmpeg::avutil::AVFrame) -> Result<(), DecodeError> {
        let sample_rate = frame.sample_rate;
        let channels = frame.ch_layout().nb_channels;
        let sample_format = frame.format;
        if sample_rate <= 0
            || channels <= 0
            || channels > MAX_INPUT_CHANNELS
            || sample_format < 0
            || sample_format == ffi::AV_SAMPLE_FMT_NONE
        {
            return Err(self.core.error(
                DecodeErrorKind::InvalidAudioLayout,
                "decoded frame has invalid sample rate, channel count, or sample format",
                None,
            ));
        }
        let layout = frame.ch_layout();
        let layout_description = layout
            .describe()
            .map_err(|error| {
                self.core.error(
                    DecodeErrorKind::InvalidAudioLayout,
                    error.to_string(),
                    error.raw_error(),
                )
            })?
            .to_string_lossy()
            .into_owned();
        let source_format = (sample_rate, channels, sample_format, layout_description);
        match &self.source_format {
            Some(existing) if existing != &source_format => {
                return Err(self.core.error(
                    DecodeErrorKind::InvalidAudioLayout,
                    "audio stream changed sample format, rate, or channel layout while decoding",
                    None,
                ));
            }
            Some(_) => return Ok(()),
            None => {}
        }

        let output_layout = AVChannelLayout::from_nb_channels(i32::from(self.output_channels));
        let mut resampler = SwrContext::new(
            &output_layout,
            ffi::AV_SAMPLE_FMT_FLT,
            self.output_sample_rate as i32,
            &layout,
            sample_format as ffi::AVSampleFormat,
            sample_rate,
        )
        .map_err(|error| {
            self.core.error(
                DecodeErrorKind::Conversion,
                error.to_string(),
                error.raw_error(),
            )
        })?;
        resampler.init().map_err(|error| {
            self.core.error(
                DecodeErrorKind::Conversion,
                error.to_string(),
                error.raw_error(),
            )
        })?;
        self.source_format = Some(source_format);
        self.resampler = Some(resampler);
        Ok(())
    }

    fn convert_frame(
        &mut self,
        frame: &rsmpeg::avutil::AVFrame,
    ) -> Result<Option<AudioChunk>, DecodeError> {
        let input_samples = usize::try_from(frame.nb_samples)
            .ok()
            .filter(|value| *value > 0);
        let Some(input_samples) = input_samples else {
            return Err(self.core.error(
                DecodeErrorKind::InvalidFrame,
                "decoded audio frame has no samples",
                None,
            ));
        };
        if input_samples > MAX_INPUT_AUDIO_FRAME_SAMPLES as usize {
            return Err(self.core.error(
                DecodeErrorKind::InputLimitExceeded,
                "decoded audio frame exceeds the configured input sample limit",
                None,
            ));
        }
        let channel_count = usize::try_from(frame.ch_layout().nb_channels).map_err(|_| {
            self.core.error(
                DecodeErrorKind::InvalidAudioLayout,
                "decoded audio frame has an invalid channel count",
                None,
            )
        })?;
        // SAFETY: the sample-format discriminant was validated as non-negative and not
        // AV_SAMPLE_FMT_NONE; this query reads no frame memory.
        let bytes_per_sample =
            unsafe { ffi::av_get_bytes_per_sample(frame.format as ffi::AVSampleFormat) };
        // SAFETY: the same validated format value is passed to FFmpeg's read-only format query.
        let is_planar =
            unsafe { ffi::av_sample_fmt_is_planar(frame.format as ffi::AVSampleFormat) } != 0;
        if bytes_per_sample <= 0
            || channel_count == 0
            || channel_count > MAX_INPUT_CHANNELS as usize
        {
            return Err(self.core.error(
                DecodeErrorKind::InvalidAudioLayout,
                "decoded audio frame has unsupported sample format or channel count",
                None,
            ));
        }
        let bytes_per_plane = input_samples
            .checked_mul(bytes_per_sample as usize)
            .and_then(|bytes| {
                if is_planar {
                    Some(bytes)
                } else {
                    bytes.checked_mul(channel_count)
                }
            })
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "decoded audio plane size overflowed",
                    None,
                )
            })?;
        if frame.linesize[0] <= 0 || (frame.linesize[0] as usize) < bytes_per_plane {
            return Err(self.core.error(
                DecodeErrorKind::InvalidStride,
                "decoded audio frame has an invalid or undersized linesize",
                None,
            ));
        }
        if frame.extended_data.is_null() {
            return Err(self.core.error(
                DecodeErrorKind::InvalidFrame,
                "decoded audio frame has no sample plane table",
                None,
            ));
        }
        let plane_count = if is_planar { channel_count } else { 1 };
        // SAFETY: FFmpeg owns `extended_data` for this live frame. The channel count is limited
        // and validated, the pointer table is read-only, and no plane pointer escapes this call.
        let planes = unsafe { std::slice::from_raw_parts(frame.extended_data, plane_count) };
        if planes.iter().any(|plane| plane.is_null()) {
            return Err(self.core.error(
                DecodeErrorKind::InvalidFrame,
                "decoded audio frame contains a null sample plane",
                None,
            ));
        }

        let max_samples = self.max_chunk_sample_frames()?;
        let mut samples = self.allocate_output(max_samples)?;
        let resampler = self.resampler.as_mut().ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::Conversion,
                "audio resampler was not initialized",
                None,
            )
        })?;
        let required = resampler.get_out_samples(frame.nb_samples);
        if required < 0 || required as usize > max_samples {
            return Err(self.core.error(
                DecodeErrorKind::InputLimitExceeded,
                "decoded audio frame exceeds the configured 100 ms output chunk limit",
                None,
            ));
        }
        let mut output_planes = [samples.as_mut_ptr().cast::<u8>()];
        // SAFETY: FFmpeg owns the validated input sample planes for this live AVFrame. The
        // interleaved f32 output buffer is sized for the checked resampler upper bound and the
        // configured channel count; pointers are used synchronously and never retained.
        let written = unsafe {
            resampler.convert(
                output_planes.as_mut_ptr(),
                max_samples as i32,
                frame.extended_data.cast(),
                frame.nb_samples,
            )
        }
        .map_err(|error| {
            self.core.error(
                DecodeErrorKind::Conversion,
                error.to_string(),
                error.raw_error(),
            )
        })?;
        if written < 0 || written as usize > max_samples {
            return Err(self.core.error(
                DecodeErrorKind::Conversion,
                "resampler returned an invalid sample count",
                None,
            ));
        }
        if written == 0 {
            return Ok(None);
        }
        let sample_count = (written as usize)
            .checked_mul(usize::from(self.output_channels))
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "converted audio sample count overflowed",
                    None,
                )
            })?;
        samples.truncate(sample_count);
        let timestamp = self.take_timestamp(written as usize)?;
        Ok(Some(AudioChunk::new(
            timestamp,
            self.output_sample_rate,
            self.output_channels,
            written as usize,
            samples,
        )))
    }

    fn max_chunk_sample_frames(&self) -> Result<usize, DecodeError> {
        let frames = (u64::from(self.output_sample_rate) * u64::from(MAX_CHUNK_DURATION_MILLIS)
            / 1_000)
            .max(1);
        usize::try_from(frames).map_err(|_| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "100 ms audio chunk size does not fit memory indexing",
                None,
            )
        })
    }

    fn allocate_output(&self, sample_frames: usize) -> Result<Vec<f32>, DecodeError> {
        let elements = sample_frames
            .checked_mul(usize::from(self.output_channels))
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "audio output element count overflowed",
                    None,
                )
            })?;
        let bytes = elements
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "audio output byte size overflowed",
                    None,
                )
            })?;
        if bytes > MAX_CHUNK_BYTES {
            return Err(self.core.error(
                DecodeErrorKind::InputLimitExceeded,
                "audio output chunk exceeds the 64 MiB safety budget",
                None,
            ));
        }
        let mut samples = Vec::new();
        samples.try_reserve_exact(elements).map_err(|error| {
            self.core.error(
                DecodeErrorKind::AllocationFailed,
                format!("could not allocate the bounded PCM output: {error}"),
                None,
            )
        })?;
        samples.resize(elements, 0.0);
        Ok(samples)
    }

    fn take_timestamp(
        &mut self,
        sample_frames: usize,
    ) -> Result<Option<StreamTimestamp>, DecodeError> {
        let Some(cursor) = self.timestamp_cursor.as_mut() else {
            return Ok(None);
        };
        let timestamp = StreamTimestamp::new(cursor.pts, self.core.time_base());
        let numerator = i128::try_from(sample_frames)
            .ok()
            .and_then(|frames| {
                frames
                    .checked_mul(i128::from(self.core.time_base().denominator()))
                    .and_then(|value| value.checked_add(cursor.remainder))
            })
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "audio timestamp increment overflowed",
                    None,
                )
            })?;
        let denominator = i128::from(self.output_sample_rate)
            .checked_mul(i128::from(self.core.time_base().numerator()))
            .filter(|value| *value > 0)
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::InvalidMetadata,
                    "audio timestamp time base is invalid",
                    None,
                )
            })?;
        let delta = numerator / denominator;
        cursor.remainder = numerator % denominator;
        let delta = i64::try_from(delta).map_err(|_| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "audio timestamp increment does not fit i64",
                None,
            )
        })?;
        cursor.pts = cursor.pts.checked_add(delta).ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "audio timestamp overflowed",
                None,
            )
        })?;
        Ok(Some(timestamp))
    }
}

struct TimestampCursor {
    pts: i64,
    remainder: i128,
}

impl TimestampCursor {
    fn new(timestamp: StreamTimestamp) -> Self {
        Self {
            pts: timestamp.pts(),
            remainder: 0,
        }
    }
}

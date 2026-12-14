use std::path::Path;

use rsmpeg::{ffi, swscale::SwsContext};

use super::{
    timestamp, DecoderCore, MediaKind, MAX_INPUT_HEIGHT, MAX_INPUT_PIXELS, MAX_INPUT_WIDTH,
};
use crate::{
    error::{DecodeError, DecodeErrorKind},
    metadata::VideoFrame,
};

const PREVIEW_WIDTH: u32 = 1_280;
const PREVIEW_HEIGHT: u32 = 720;
const RGBA_CHANNELS: usize = 4;

pub struct VideoDecoder {
    core: DecoderCore,
    scaler: Option<SwsContext>,
    scaler_config: Option<(i32, i32, ffi::AVPixelFormat, i32, i32)>,
}

impl VideoDecoder {
    pub fn open(path: &Path, stream_index: usize) -> Result<Self, DecodeError> {
        Ok(Self {
            core: DecoderCore::open(path, stream_index, MediaKind::Video)?,
            scaler: None,
            scaler_config: None,
        })
    }

    pub fn next_frame(&mut self) -> Result<Option<VideoFrame>, DecodeError> {
        let Some(frame) = self.core.next_frame()? else {
            return Ok(None);
        };
        let source_width = checked_frame_dimension(frame.width, "width", self.core.path())?;
        let source_height = checked_frame_dimension(frame.height, "height", self.core.path())?;
        let pixels = u64::from(source_width)
            .checked_mul(u64::from(source_height))
            .ok_or_else(|| {
                self.core.error(
                    DecodeErrorKind::BufferSizeOverflow,
                    "decoded video dimensions overflow the pixel count",
                    None,
                )
            })?;
        if source_width > MAX_INPUT_WIDTH
            || source_height > MAX_INPUT_HEIGHT
            || pixels > MAX_INPUT_PIXELS
        {
            return Err(self.core.error(
                DecodeErrorKind::InputLimitExceeded,
                "decoded video frame exceeds decoder safety limits",
                None,
            ));
        }

        let source_format = frame.format as ffi::AVPixelFormat;
        if frame.format < 0 || source_format == ffi::AV_PIX_FMT_NONE {
            return Err(self.core.error(
                DecodeErrorKind::InvalidFrame,
                "decoded frame has an invalid pixel format",
                None,
            ));
        }
        // SAFETY: `source_format` is checked against AV_PIX_FMT_NONE and comes from the live
        // FFmpeg-owned decoded frame; this read-only utility retains no frame pointer.
        let source_plane_count = unsafe { ffi::av_pix_fmt_count_planes(source_format) };
        if !(1..=8).contains(&source_plane_count) {
            return Err(self.core.error(
                DecodeErrorKind::InvalidFrame,
                "decoded frame has an unsupported plane count",
                None,
            ));
        }
        for plane in 0..source_plane_count as usize {
            let data = frame.data[plane];
            let stride = frame.linesize[plane];
            // SAFETY: the pixel format and positive width were validated from the decoded frame;
            // this utility only computes the required row size and does not access frame memory.
            let minimum_stride = unsafe {
                ffi::av_image_get_linesize(source_format, source_width as i32, plane as i32)
            };
            if data.is_null() || stride == 0 || minimum_stride <= 0 {
                return Err(self.core.error(
                    DecodeErrorKind::InvalidStride,
                    "decoded frame has a null plane or invalid stride",
                    None,
                ));
            }
            if stride.unsigned_abs() < minimum_stride as u32 {
                return Err(self.core.error(
                    DecodeErrorKind::InvalidStride,
                    "decoded frame stride is shorter than its pixel row",
                    None,
                ));
            }
        }

        let (width, height) = preview_dimensions(source_width, source_height);
        let width_i32 = i32::try_from(width).map_err(|_| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "preview width does not fit FFmpeg's dimension type",
                None,
            )
        })?;
        let height_i32 = i32::try_from(height).map_err(|_| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "preview height does not fit FFmpeg's dimension type",
                None,
            )
        })?;
        let stride = width.checked_mul(RGBA_CHANNELS).ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "preview row size overflowed",
                None,
            )
        })?;
        let buffer_len = stride.checked_mul(height as usize).ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "preview buffer size overflowed",
                None,
            )
        })?;
        let stride_i32 = i32::try_from(stride).map_err(|_| {
            self.core.error(
                DecodeErrorKind::BufferSizeOverflow,
                "preview stride does not fit FFmpeg's stride type",
                None,
            )
        })?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(buffer_len).map_err(|error| {
            self.core.error(
                DecodeErrorKind::AllocationFailed,
                format!("could not allocate the bounded RGBA output: {error}"),
                None,
            )
        })?;
        rgba.resize(buffer_len, 0);

        self.configure_scaler(
            frame.width,
            frame.height,
            source_format,
            width_i32,
            height_i32,
        )?;
        let scaler = self.scaler.as_mut().ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::Conversion,
                "video scaler was not initialized",
                None,
            )
        })?;
        let destination_data = [rgba.as_mut_ptr()];
        let destination_stride = [stride_i32];
        // SAFETY: the AVFrame owns the validated source planes/strides for this synchronous
        // call. The destination Vec was checked and fully sized for width * height * RGBA bytes;
        // its stride is checked, and neither pointer is retained or shared across threads.
        let scaled_rows = unsafe {
            ffi::sws_scale(
                scaler.as_mut_ptr(),
                frame.data.as_ptr().cast(),
                frame.linesize.as_ptr(),
                0,
                frame.height,
                destination_data.as_ptr(),
                destination_stride.as_ptr(),
            )
        };
        if scaled_rows != height_i32 {
            return Err(self.core.error(
                DecodeErrorKind::Conversion,
                format!("libswscale produced {scaled_rows} rows, expected {height_i32}"),
                (scaled_rows < 0).then_some(scaled_rows),
            ));
        }

        Ok(Some(VideoFrame::new(
            timestamp(frame.pts, self.core.time_base()),
            width as u32,
            height,
            rgba,
        )))
    }

    fn configure_scaler(
        &mut self,
        source_width: i32,
        source_height: i32,
        source_format: ffi::AVPixelFormat,
        target_width: i32,
        target_height: i32,
    ) -> Result<(), DecodeError> {
        let config = (
            source_width,
            source_height,
            source_format,
            target_width,
            target_height,
        );
        if self.scaler_config == Some(config) {
            return Ok(());
        }

        let scaler = match self.scaler.take() {
            Some(scaler) => scaler.get_cached_context(
                source_width,
                source_height,
                source_format,
                target_width,
                target_height,
                ffi::AV_PIX_FMT_RGBA,
                ffi::SWS_BILINEAR,
                None,
                None,
                None,
            ),
            None => SwsContext::get_context(
                source_width,
                source_height,
                source_format,
                target_width,
                target_height,
                ffi::AV_PIX_FMT_RGBA,
                ffi::SWS_BILINEAR,
                None,
                None,
                None,
            ),
        }
        .ok_or_else(|| {
            self.core.error(
                DecodeErrorKind::Conversion,
                "could not initialize libswscale for the decoded frame",
                None,
            )
        })?;
        self.scaler = Some(scaler);
        self.scaler_config = Some(config);
        Ok(())
    }
}

fn checked_frame_dimension(value: i32, name: &str, core_path: &Path) -> Result<u32, DecodeError> {
    u32::try_from(value)
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| {
            DecodeError::new(
                DecodeErrorKind::InvalidFrame,
                Some(core_path.to_path_buf()),
                format!("decoded frame has invalid {name}"),
                None,
            )
        })
}

fn preview_dimensions(source_width: u32, source_height: u32) -> (usize, u32) {
    if source_width <= PREVIEW_WIDTH && source_height <= PREVIEW_HEIGHT {
        return (source_width as usize, source_height);
    }

    let width_limited_height =
        u64::from(source_height) * u64::from(PREVIEW_WIDTH) / u64::from(source_width);
    if width_limited_height <= u64::from(PREVIEW_HEIGHT) {
        (PREVIEW_WIDTH as usize, width_limited_height.max(1) as u32)
    } else {
        let height_limited_width =
            u64::from(source_width) * u64::from(PREVIEW_HEIGHT) / u64::from(source_height);
        (height_limited_width.max(1) as usize, PREVIEW_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::{preview_dimensions, PREVIEW_HEIGHT, PREVIEW_WIDTH};

    #[test]
    fn preview_dimensions_fit_without_upscaling() {
        assert_eq!(preview_dimensions(320, 180), (320, 180));
        assert_eq!(preview_dimensions(1920, 1080), (1280, 720));
        assert_eq!(preview_dimensions(4000, 3000), (960, 720));
        assert!(preview_dimensions(320, 180).0 <= PREVIEW_WIDTH as usize);
        assert!(preview_dimensions(320, 180).1 <= PREVIEW_HEIGHT);
    }
}

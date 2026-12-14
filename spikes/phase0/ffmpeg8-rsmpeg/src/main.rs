use std::ffi::CStr;

use rsmpeg::avcodec::AVCodec;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let h264_name = CStr::from_bytes_with_nul(b"h264\0")?;
    let decoder = AVCodec::find_decoder_by_name(h264_name)
        .ok_or("FFmpeg H.264 decoder is unavailable")?;

    println!("FFmpeg H.264 decoder: {}", decoder.name().to_string_lossy());
    Ok(())
}

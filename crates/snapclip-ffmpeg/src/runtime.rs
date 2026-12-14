use std::ffi::CStr;

use rsmpeg::avutil::{version_info, AvVersion};

use crate::error::{ProbeError, ProbeErrorKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FFmpegLibraryVersion {
    pub major: u8,
    pub minor: u8,
    pub micro: u8,
}

impl From<AvVersion> for FFmpegLibraryVersion {
    fn from(version: AvVersion) -> Self {
        Self {
            major: version.major,
            minor: version.minor,
            micro: version.micro,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FFmpegLibraryInfo {
    pub name: &'static str,
    pub headers_version: FFmpegLibraryVersion,
    pub linked_version: FFmpegLibraryVersion,
    pub license: String,
    pub configuration: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FFmpegRuntimeInfo {
    pub ffmpeg_version: String,
    pub libraries: Vec<FFmpegLibraryInfo>,
}

pub fn initialize() -> Result<FFmpegRuntimeInfo, ProbeError> {
    runtime_info()
}

pub fn runtime_info() -> Result<FFmpegRuntimeInfo, ProbeError> {
    let libraries = vec![
        library_info(
            "avformat",
            rsmpeg::avformat::VERSION,
            rsmpeg::avformat::version(),
            rsmpeg::avformat::license(),
            rsmpeg::avformat::configuration(),
        ),
        library_info(
            "avcodec",
            rsmpeg::avcodec::VERSION,
            rsmpeg::avcodec::version(),
            rsmpeg::avcodec::license(),
            rsmpeg::avcodec::configuration(),
        ),
        library_info(
            "avutil",
            rsmpeg::avutil::VERSION,
            rsmpeg::avutil::version(),
            rsmpeg::avutil::license(),
            rsmpeg::avutil::configuration(),
        ),
        library_info(
            "swscale",
            rsmpeg::swscale::VERSION,
            rsmpeg::swscale::version(),
            rsmpeg::swscale::license(),
            rsmpeg::swscale::configuration(),
        ),
        library_info(
            "swresample",
            rsmpeg::swresample::VERSION,
            rsmpeg::swresample::version(),
            rsmpeg::swresample::license(),
            rsmpeg::swresample::configuration(),
        ),
    ];

    if let Some(library) = libraries
        .iter()
        .find(|library| library.headers_version.major != library.linked_version.major)
    {
        return Err(ProbeError::new(
            ProbeErrorKind::RuntimeVersionMismatch,
            None,
            format!(
                "{} headers {}.{}.{} do not match linked library {}.{}.{}",
                library.name,
                library.headers_version.major,
                library.headers_version.minor,
                library.headers_version.micro,
                library.linked_version.major,
                library.linked_version.minor,
                library.linked_version.micro
            ),
            None,
        ));
    }

    Ok(FFmpegRuntimeInfo {
        ffmpeg_version: version_info().to_string_lossy().into_owned(),
        libraries,
    })
}

fn library_info(
    name: &'static str,
    headers_version: AvVersion,
    linked_version: AvVersion,
    license: &CStr,
    configuration: &CStr,
) -> FFmpegLibraryInfo {
    FFmpegLibraryInfo {
        name,
        headers_version: headers_version.into(),
        linked_version: linked_version.into(),
        license: license.to_string_lossy().into_owned(),
        configuration: configuration.to_string_lossy().into_owned(),
    }
}

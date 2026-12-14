use std::{error::Error, fmt, path::PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecodeErrorKind {
    PathNotUnicode,
    PathContainsNul,
    OpenInput,
    NoStreams,
    InvalidStreamIndex,
    InvalidStreamTable,
    WrongStreamKind,
    DecoderUnavailable,
    InvalidMetadata,
    InputLimitExceeded,
    InvalidFrame,
    InvalidStride,
    InvalidAudioLayout,
    InvalidOutputConfig,
    BufferSizeOverflow,
    AllocationFailed,
    Demux,
    Decoder,
    Conversion,
    NoProgress,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodeError {
    kind: DecodeErrorKind,
    path: Option<PathBuf>,
    message: String,
    ffmpeg_error_code: Option<i32>,
}

impl DecodeError {
    pub(crate) fn new(
        kind: DecodeErrorKind,
        path: Option<PathBuf>,
        message: impl Into<String>,
        ffmpeg_error_code: Option<i32>,
    ) -> Self {
        Self {
            kind,
            path,
            message: message.into(),
            ffmpeg_error_code,
        }
    }

    pub fn kind(&self) -> &DecodeErrorKind {
        &self.kind
    }

    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn ffmpeg_error_code(&self) -> Option<i32> {
        self.ffmpeg_error_code
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(path) => write!(
                formatter,
                "{:?} for {}: {}",
                self.kind,
                path.display(),
                self.message
            ),
            None => write!(formatter, "{:?}: {}", self.kind, self.message),
        }
    }
}

impl Error for DecodeError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProbeErrorKind {
    PathNotUnicode,
    PathContainsNul,
    OpenInput,
    FindStreamInfo,
    NoStreams,
    InvalidContainerMetadata,
    InvalidStreamTable,
    InvalidStreamMetadata,
    RuntimeVersionMismatch,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeError {
    kind: ProbeErrorKind,
    path: Option<PathBuf>,
    message: String,
    ffmpeg_error_code: Option<i32>,
}

impl ProbeError {
    pub(crate) fn new(
        kind: ProbeErrorKind,
        path: Option<PathBuf>,
        message: impl Into<String>,
        ffmpeg_error_code: Option<i32>,
    ) -> Self {
        Self {
            kind,
            path,
            message: message.into(),
            ffmpeg_error_code,
        }
    }

    pub fn kind(&self) -> &ProbeErrorKind {
        &self.kind
    }

    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn ffmpeg_error_code(&self) -> Option<i32> {
        self.ffmpeg_error_code
    }
}

impl fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(path) => write!(
                formatter,
                "{:?} for {}: {}",
                self.kind,
                path.display(),
                self.message
            ),
            None => write!(formatter, "{:?}: {}", self.kind, self.message),
        }
    }
}

impl Error for ProbeError {}

use std::{error::Error, fmt};

#[derive(Debug)]
pub enum AudioError {
    NoDefaultOutputDevice,
    DeviceEnumeration(String),
    UnsupportedOutputConfiguration,
    DeviceConfiguration(String),
    StreamBuild(String),
    StreamPlay(String),
    StreamPause(String),
    StreamStopped,
    QueueFull,
    InvalidPcm(&'static str),
    InvalidMix(&'static str),
    TimestampOverflow,
    OutputStreamFailed,
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDefaultOutputDevice => formatter.write_str("no default audio output device"),
            Self::DeviceEnumeration(message) => {
                write!(formatter, "could not enumerate audio devices: {message}")
            }
            Self::UnsupportedOutputConfiguration => {
                formatter.write_str("no supported mono or stereo output configuration")
            }
            Self::DeviceConfiguration(message) => {
                write!(
                    formatter,
                    "could not inspect audio device configuration: {message}"
                )
            }
            Self::StreamBuild(message) => {
                write!(formatter, "could not build audio stream: {message}")
            }
            Self::StreamPlay(message) => {
                write!(formatter, "could not start audio stream: {message}")
            }
            Self::StreamPause(message) => {
                write!(formatter, "could not pause audio stream: {message}")
            }
            Self::StreamStopped => formatter.write_str("audio output stream is stopped"),
            Self::QueueFull => formatter.write_str("audio output ring buffer is full"),
            Self::InvalidPcm(message) => write!(formatter, "invalid PCM block: {message}"),
            Self::InvalidMix(message) => write!(formatter, "invalid audio mix: {message}"),
            Self::TimestampOverflow => formatter.write_str("audio timestamp arithmetic overflowed"),
            Self::OutputStreamFailed => formatter.write_str("audio output stream failed"),
        }
    }
}

impl Error for AudioError {}

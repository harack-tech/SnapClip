use std::env;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::process::{Command, ExitCode};

const DIAGNOSTICS_ARGUMENT: &str = "--diagnostics";

#[derive(Debug, PartialEq, Eq)]
enum StartupMode {
    Normal,
    Diagnostics,
}

#[derive(Debug)]
enum AppError {
    UnexpectedArgument(OsString),
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedArgument(argument) => {
                write!(formatter, "unexpected argument: {argument:?}")
            }
        }
    }
}

impl Error for AppError {}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("snapclip-app: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), AppError> {
    match parse_arguments(env::args_os().skip(1))? {
        StartupMode::Normal => Ok(()),
        StartupMode::Diagnostics => {
            print_diagnostics();
            Ok(())
        }
    }
}

fn parse_arguments(arguments: impl IntoIterator<Item = OsString>) -> Result<StartupMode, AppError> {
    let mut arguments = arguments.into_iter();
    match arguments.next() {
        None => Ok(StartupMode::Normal),
        Some(argument) if argument == OsStr::new(DIAGNOSTICS_ARGUMENT) => {
            if let Some(extra_argument) = arguments.next() {
                return Err(AppError::UnexpectedArgument(extra_argument));
            }
            Ok(StartupMode::Diagnostics)
        }
        Some(argument) => Err(AppError::UnexpectedArgument(argument)),
    }
}

fn print_diagnostics() {
    eprintln!("snapclip_diagnostics=begin");
    eprintln!("version={}", env!("CARGO_PKG_VERSION"));
    print_optional_metadata("build_number", option_env!("SNAPCLIP_BUILD_NUMBER"));
    print_optional_metadata("git_commit", option_env!("SNAPCLIP_GIT_COMMIT"));
    eprintln!("target_os={}", env::consts::OS);
    eprintln!("target_arch={}", env::consts::ARCH);
    report_ffmpeg_cli();
    eprintln!("snapclip_diagnostics=end");
}

fn print_optional_metadata(name: &str, value: Option<&str>) {
    match value {
        Some(value) => eprintln!("{name}={value}"),
        None => eprintln!("{name}=not_provided"),
    }
}

fn report_ffmpeg_cli() {
    match Command::new("ffmpeg").arg("-version").output() {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let lines = stdout.lines().chain(stderr.lines()).collect::<Vec<_>>();
            match lines
                .iter()
                .copied()
                .find(|line| line.starts_with("ffmpeg version"))
            {
                Some(version_line) => {
                    eprintln!("ffmpeg_cli=available");
                    eprintln!("ffmpeg_version={version_line}");
                }
                None => {
                    eprintln!("ffmpeg_cli=unrecognized_version_output");
                    return;
                }
            }
            match lines
                .iter()
                .copied()
                .find(|line| line.starts_with("configuration:"))
            {
                Some(configuration) => eprintln!("ffmpeg_build_configuration={configuration}"),
                None => eprintln!("ffmpeg_build_configuration=not_reported"),
            }
            for library_info in lines
                .iter()
                .filter(|line| line.starts_with("libav") || line.starts_with("libsw"))
            {
                eprintln!("ffmpeg_library={library_info}");
            }
        }
        Ok(output) => eprintln!("ffmpeg_cli=failed (status={})", output.status),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("ffmpeg_cli=not_detected");
        }
        Err(error) => eprintln!("ffmpeg_cli=query_error: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_arguments, AppError, StartupMode, DIAGNOSTICS_ARGUMENT};
    use std::ffi::OsString;

    #[test]
    fn no_arguments_select_normal_startup() {
        assert_eq!(
            parse_arguments(std::iter::empty()).expect("empty arguments are valid"),
            StartupMode::Normal
        );
    }

    #[test]
    fn diagnostics_flag_selects_diagnostic_startup() {
        let arguments = [OsString::from(DIAGNOSTICS_ARGUMENT)];
        assert_eq!(
            parse_arguments(arguments).expect("diagnostics flag is valid"),
            StartupMode::Diagnostics
        );
    }

    #[test]
    fn unknown_arguments_are_rejected() {
        let arguments = [OsString::from("--unknown")];
        assert!(matches!(
            parse_arguments(arguments),
            Err(AppError::UnexpectedArgument(_))
        ));
    }

    #[test]
    fn extra_arguments_after_diagnostics_are_rejected() {
        let arguments = [
            OsString::from(DIAGNOSTICS_ARGUMENT),
            OsString::from("unexpected"),
        ];
        assert!(matches!(
            parse_arguments(arguments),
            Err(AppError::UnexpectedArgument(_))
        ));
    }
}

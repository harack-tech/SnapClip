use std::env;
use std::error::Error;
use std::io;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("CLI_PROBE_ERROR: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let Some(program) = args.next() else {
        eprintln!("usage: phase0-ffmpeg-cli-probe <ffmpeg-path> [expected-major] [encoder]");
        return Ok(ExitCode::from(2));
    };
    let expected_major = match args.next() {
        Some(value) => value.into_string().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected major must be valid UTF-8",
            )
        })?,
        None => "8".to_owned(),
    };
    let encoder = match args.next() {
        Some(value) => value.into_string().map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "encoder name must be valid UTF-8")
        })?,
        None => "libx264".to_owned(),
    };
    if args.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "too many arguments").into());
    }

    let version = match Command::new(&program)
        .args(["-hide_banner", "-version"])
        .output()
    {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            eprintln!("CLI_VERSION_FAILED: exit status {}", output.status);
            return Ok(ExitCode::from(2));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            eprintln!("CLI_NOT_FOUND: {}", program.to_string_lossy());
            return Ok(ExitCode::from(2));
        }
        Err(error) => return Err(Box::new(error)),
    };
    let version_text = format!(
        "{}{}",
        String::from_utf8_lossy(&version.stdout),
        String::from_utf8_lossy(&version.stderr)
    );
    let Some(version_line) = version_text.lines().find(|line| line.starts_with("ffmpeg version"))
    else {
        eprintln!("CLI_VERSION_UNRECOGNIZED");
        return Ok(ExitCode::from(2));
    };
    println!("CLI_VERSION: {version_line}");
    let mut compatible = true;
    if !version_line.starts_with(&format!("ffmpeg version {expected_major}.")) {
        println!("CLI_VERSION_MISMATCH: expected major {expected_major}");
        compatible = false;
    }

    let encoders = Command::new(&program)
        .args(["-hide_banner", "-encoders"])
        .output()?;
    if !encoders.status.success() {
        eprintln!("CLI_ENCODER_QUERY_FAILED: exit status {}", encoders.status);
        return Ok(ExitCode::from(2));
    }
    let encoder_text = format!(
        "{}{}",
        String::from_utf8_lossy(&encoders.stdout),
        String::from_utf8_lossy(&encoders.stderr)
    );
    let available = encoder_text
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(encoder.as_str()));
    if available {
        println!("ENCODER_AVAILABLE: {encoder}");
    } else {
        println!("ENCODER_UNAVAILABLE: {encoder}");
        compatible = false;
    }
    Ok(if compatible {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    })
}

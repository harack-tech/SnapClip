$ErrorActionPreference = "Stop"

if ($env:OS -ne "Windows_NT") {
    throw "Run this probe on Windows 10 or 11."
}

$os = Get-CimInstance Win32_OperatingSystem
Write-Output "Windows: $($os.Caption) $($os.Version)"
rustc --version
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$manifest = "spikes/phase0/cpal-versions/Cargo.toml"
foreach ($feature in @("candidate-017", "candidate-018")) {
    Write-Output "=== $feature ==="
    cargo +1.100.1 run --release --manifest-path $manifest `
        --no-default-features --features $feature
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
}

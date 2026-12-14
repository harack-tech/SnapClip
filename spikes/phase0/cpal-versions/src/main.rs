use std::error::Error;

#[cfg(feature = "candidate-017")]
use cpal_017::traits::HostTrait as HostTrait017;
#[cfg(feature = "candidate-018")]
use cpal_018::traits::HostTrait as HostTrait018;

#[cfg(not(any(
    feature = "candidate-017",
    feature = "candidate-018",
    feature = "candidate-both"
)))]
compile_error!("select candidate-017, candidate-018, or candidate-both");

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(feature = "candidate-017")]
    check_017()?;
    #[cfg(feature = "candidate-018")]
    check_018()?;
    Ok(())
}

#[cfg(feature = "candidate-017")]
fn check_017() -> Result<(), Box<dyn Error>> {
    let host_017 = cpal_017::default_host();
    let devices_017 = host_017.output_devices()?;
    println!(
        "cpal_0_17_3_host={:?} output_devices={}",
        host_017.id(),
        devices_017.count()
    );
    Ok(())
}

#[cfg(feature = "candidate-018")]
fn check_018() -> Result<(), Box<dyn Error>> {
    let host_018 = cpal_018::default_host();
    let devices_018 = host_018.output_devices()?;
    println!(
        "cpal_0_18_2_host={:?} output_devices={}",
        host_018.id(),
        devices_018.count()
    );
    Ok(())
}

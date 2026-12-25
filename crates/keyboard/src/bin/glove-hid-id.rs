//! Run by udev (`60-glove-keyboard.rules`) for each hidraw device, as root: prints a property
//! when the device is the configuration interface of a keyboard. The rule gives only that one
//! to the user of the session; the interfaces the typing goes through stay closed.

#[path = "../descriptor.rs"]
mod descriptor;

fn main() {
    let Some(dev) = std::env::var_os("DEVPATH") else { std::process::exit(1) };
    let path = format!("/sys{}/device/report_descriptor", dev.to_string_lossy());
    match std::fs::read(path) {
        Ok(d) if descriptor::is_config(&d) => println!("ID_GLOVE_KEYBOARD=1"),
        Ok(_) => {}
        Err(_) => std::process::exit(1),
    }
}

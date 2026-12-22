//! The window on its own: no console appears behind it on Windows.
#![windows_subsystem = "windows"]

fn main() {
    if let Err(e) = start() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("SpotDL Buddy")
            .set_description(format!("{e:#}"))
            .show();
        std::process::exit(1);
    }
}

fn start() -> anyhow::Result<()> {
    if !spotdl::config::config_file().exists() {
        spotdl::config::write_config(&Default::default())?;
    }
    let settings = spotdl::config::load(&Default::default(), false)?;
    spotdl::logger::init(&settings.log_level);
    spotdl::net::set_proxy(settings.proxy.as_deref())?;
    spotdl::gui::run(settings)
}

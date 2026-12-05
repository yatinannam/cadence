//! What `cadence` prints at startup: the URL, a QR code for phones, and two hints.

use qrcode::QrCode;
use qrcode::render::unicode::Dense1x2;

pub fn banner(url: &str, device: &str, buffer_ms: u32) -> String {
    let qr = QrCode::new(url.as_bytes())
        .map(|code| {
            code.render::<Dense1x2>()
                // Inverted for dark terminals: light modules on a dark background.
                .dark_color(Dense1x2::Light)
                .light_color(Dense1x2::Dark)
                .quiet_zone(true)
                .build()
        })
        .unwrap_or_else(|_| String::from("(QR code unavailable; type the URL instead)"));
    format!(
        "\nCadence is streaming what this computer plays.\n\n\
         Open on each phone (same Wi-Fi):  {url}\n\n{qr}\n\n\
         Capturing: {device}   Buffer: {buffer_ms} ms\n\n\
         Mute this computer's speakers: receivers play {buffer_ms} ms behind, so its own sound would echo.\n\
         Phones can't connect? Allow cadence through Windows Firewall and set your Wi-Fi to Private. See docs/dev-setup.md.\n\n\
         Press Ctrl+C to stop.\n"
    )
}

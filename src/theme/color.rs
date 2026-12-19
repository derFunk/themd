//! Colour names, `#rrggbb` and 256-colour indexes.

use anyhow::{Context, Result, bail};
use ratatui::style::Color;

/// Colour names, `#rrggbb`, or a 256-colour index.
pub fn parse_color(s: &str) -> Result<Color> {
    let name = s.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    Ok(match name.as_str() {
        "reset" | "default" | "none" => Color::Reset,
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" | "brown" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "gray" | "grey" | "light_gray" | "light_grey" => Color::Gray,
        "dark_gray" | "dark_grey" | "bright_black" => Color::DarkGray,
        "light_red" | "bright_red" => Color::LightRed,
        "light_green" | "bright_green" => Color::LightGreen,
        "light_yellow" | "bright_yellow" => Color::LightYellow,
        "light_blue" | "bright_blue" => Color::LightBlue,
        "light_magenta" | "bright_magenta" => Color::LightMagenta,
        "light_cyan" | "bright_cyan" => Color::LightCyan,
        "white" | "bright_white" => Color::White,
        hex if hex.starts_with('#') && hex.len() == 7 => {
            let rgb = u32::from_str_radix(&hex[1..], 16).with_context(|| format!("bad colour '{s}'"))?;
            let [_, red, green, blue] = rgb.to_be_bytes();
            Color::Rgb(red, green, blue)
        }
        other => match other.parse::<u8>() {
            Ok(index) => Color::Indexed(index),
            Err(_) => bail!("unknown colour '{s}' (use a name, #rrggbb or 0-255)"),
        },
    })
}

//! car_lights strings, owned by the mod.

/// Tile label for `lang_code` (unknown falls back to English).
pub fn tile_label(lang_code: &str) -> &'static str {
    match lang_code {
        "fr" => "Feux",
        "de" => "Lichter",
        "es" => "Luces",
        "it" => "Luci",
        "pt" => "Luzes",
        "ru" => "Фары",
        _ => "Car Lights",
    }
}

/// One-line description for the About page.
pub fn describe(lang_code: &str) -> &'static str {
    match lang_code {
        "fr" => "Flashs des phares façon police : motif, vitesse, délai (peut être vu en ligne).",
        _ => "Police-style headlight flashes: pattern, speed, delay (may be seen online).",
    }
}

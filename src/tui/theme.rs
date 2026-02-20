use ratatui::style::Color;

/// Catppuccin Mocha color palette.
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub muted: Color,
    pub selected_bg: Color,
    pub surface0: Color,
    pub surface1: Color,
    pub overlay0: Color,
}

pub const MOCHA: Theme = Theme {
    bg: Color::Rgb(30, 30, 46),          // #1e1e2e
    fg: Color::Rgb(205, 214, 244),       // #cdd6f4
    accent: Color::Rgb(137, 180, 250),   // #89b4fa (blue)
    success: Color::Rgb(166, 227, 161),  // #a6e3a1 (green)
    warning: Color::Rgb(249, 226, 175),  // #f9e2af (yellow)
    error: Color::Rgb(243, 139, 168),    // #f38ba8 (red)
    muted: Color::Rgb(108, 112, 134),    // #6c7086
    selected_bg: Color::Rgb(49, 50, 68), // #313244
    surface0: Color::Rgb(49, 50, 68),    // #313244
    surface1: Color::Rgb(69, 71, 90),    // #45475a
    overlay0: Color::Rgb(108, 112, 134), // #6c7086
};

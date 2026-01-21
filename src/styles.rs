use console::Style;

pub struct Styles {
    pub success: Style,
    pub warning: Style,
    pub error: Style,
    pub info: Style,
    pub header: Style,
    pub dim: Style,
    pub worker_styles: Vec<Style>,
}

impl Styles {
    pub fn new() -> Self {
        Self {
            success: Style::new().green().bold(),
            warning: Style::new().yellow(),
            error: Style::new().red().bold(),
            info: Style::new().cyan(),
            header: Style::new().magenta().bold(),
            dim: Style::new().dim(),
            worker_styles: vec![
                Style::new().magenta(),
                Style::new().cyan(),
                Style::new().blue(),
                Style::new().green(),
                Style::new().yellow(),
                Style::new().red(),
                Style::new().white(),
                Style::new().magenta().bold(),
            ],
        }
    }

    pub fn worker_style(&self, id: usize) -> &Style {
        &self.worker_styles[id % self.worker_styles.len()]
    }

    pub fn worker_color(&self, id: usize) -> &'static str {
        match id % 8 {
            0 => "magenta",
            1 => "cyan",
            2 => "blue",
            3 => "green",
            4 => "yellow",
            5 => "red",
            6 => "white",
            _ => "bright.magenta",
        }
    }
}

impl Default for Styles {
    fn default() -> Self {
        Self::new()
    }
}

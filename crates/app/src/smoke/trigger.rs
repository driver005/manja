/// Which shell exit path a smoke run should exercise.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmokeTrigger {
    /// Close the window after the requested number of frames.
    Frames,
    /// Dispatch the Escape-bound `Quit` action.
    Escape,
    /// Simulate a user closing the window.
    Close,
    /// Dispatch the `boom` fault-injection command.
    Boom,
}

impl SmokeTrigger {
    /// Stable lowercase trigger name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Frames => "frames",
            Self::Escape => "escape",
            Self::Close => "close",
            Self::Boom => "boom",
        }
    }

    /// Parse a trigger name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "frames" | "frame" => Some(Self::Frames),
            "escape" => Some(Self::Escape),
            "close" => Some(Self::Close),
            "boom" => Some(Self::Boom),
            _ => None,
        }
    }
}

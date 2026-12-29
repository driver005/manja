use strum::{Display, EnumString, IntoStaticStr};

/// Which shell exit path a smoke run should exercise.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Display, EnumString, IntoStaticStr)]
#[strum(ascii_case_insensitive)]
pub enum SmokeTrigger {
    /// Close the window after the requested number of frames.
    #[strum(serialize = "frames", serialize = "frame")]
    Frames,
    /// Dispatch the Escape-bound `Quit` action.
    #[strum(serialize = "escape")]
    Escape,
    /// Simulate a user closing the window.
    #[strum(serialize = "close")]
    Close,
    /// Dispatch the `boom` fault-injection command.
    #[strum(serialize = "boom")]
    Boom,
}

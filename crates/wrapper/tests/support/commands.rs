use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(super) struct Commands;

impl Commands {
    pub(super) fn wrapper() -> PathBuf {
        PathBuf::from(env!("CARGO_BIN_EXE_wrapper"))
    }

    pub(super) fn run_wrapper(args: &[&str], current_dir: &Path) -> Output {
        Command::new(Self::wrapper())
            .args(args)
            .current_dir(current_dir)
            .output()
            .expect("run wrapper binary")
    }

    pub(super) fn cc(
        source: &Path,
        include: &Path,
        output: &Path,
        shared: bool,
    ) -> std::process::Output {
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let mut command = Command::new(compiler);
        command
            .arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            .arg("-Wpedantic")
            .arg("-Werror")
            .arg("-I")
            .arg(include);
        if shared {
            command
                .arg("-shared")
                .arg("-fPIC")
                .arg(source)
                .arg("-o")
                .arg(output);
        } else {
            command.arg(source).arg("-o").arg(output);
        }
        command.output().expect("run C compiler")
    }
}

fn main() -> std::process::ExitCode {
    wrapper::Cli::exit_code(std::env::args().skip(1))
}

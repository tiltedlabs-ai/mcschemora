fn main() -> std::process::ExitCode {
    mcschemora_cli::run(std::env::args_os()).into()
}

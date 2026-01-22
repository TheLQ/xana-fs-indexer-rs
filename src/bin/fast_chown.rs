use std::path::PathBuf;
use std::process::ExitCode;
use xana_commons_rs::XanaCommonsLogConfig;
use xana_commons_rs::tracing_re::{error, info};
use xana_fs_indexer_rs::fast_chown_recursive;

fn main() -> ExitCode {
    XanaCommonsLogConfig::new_default().log_init_trace();

    let mut args = std::env::args();
    let command = args.next().unwrap();

    let Some(ownership) = args.next() else {
        return print_help(&command);
    };
    let (user, group) = if let Some((user, group)) = ownership.split_once(':') {
        (Some(user), Some(group))
    } else {
        (Some(ownership.as_str()), None)
    };

    let Some(path) = args.next().map(PathBuf::from) else {
        return print_help(&command);
    };
    if !path.exists() {
        println!("{} does not exist", path.display());
        return ExitCode::FAILURE;
    }
    if !path.is_dir() {
        println!("{} does not exist", path.display());
        return ExitCode::FAILURE;
    }

    info!(
        "Set owner {} group {} path {}",
        user.unwrap_or("_EXISTING_"),
        group.unwrap_or("_EXISTING_"),
        path.display()
    );
    let mut is_success = true;
    let mut working = Vec::new();
    fast_chown_recursive(
        [path],
        user.map(|i| i.parse().unwrap()),
        group.map(|i| i.parse().unwrap()),
        |v| match v {
            Ok(v) => working.push(v),
            Err((path, e)) => {
                is_success = false;
                error!("Failed {} - {e}", path.display());
            }
        },
    );

    if is_success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_help(command: &str) -> ExitCode {
    println!("{command} <user_id>[:<group_id>] <path>");
    ExitCode::FAILURE
}

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;

fn parse_args() -> (Option<PathBuf>, bool, Option<PathBuf>, bool) {
    let mut data_dir = None;
    let mut takeover = false;
    let mut dump = None;
    let mut compare = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--data-dir" => {
                if let Some(p) = args.next() {
                    data_dir = Some(PathBuf::from(p));
                }
            }
            "--takeover" => takeover = true,
            "--compare" => compare = true,
            "--dump" => {
                if let Some(p) = args.next() {
                    dump = Some(PathBuf::from(p));
                }
            }
            _ => {}
        }
    }
    (data_dir, takeover, dump, compare)
}

fn main() {
    let (data_dir, takeover, dump, compare) = parse_args();
    if let Some(dir) = data_dir {
        desk_native::paths::set_data_dir(dir);
    }
    #[cfg(windows)]
    {
        if let Some(path) = dump {
            if let Err(e) = desk_native::host::dump_png(&path) {
                eprintln!("{e}");
                std::process::exit(1);
            }
            return;
        }
        if let Err(e) = desk_native::host::run_shell(takeover, compare) {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (takeover, compare);
        eprintln!("desk-native is Windows-only");
        std::process::exit(1);
    }
}

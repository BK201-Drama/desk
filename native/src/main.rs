use std::path::PathBuf;

fn parse_args() -> (PathBuf, bool) {
    let mut data_dir = std::env::temp_dir().join("desk-native-preview");
    let mut takeover = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--data-dir" => {
                if let Some(p) = args.next() {
                    data_dir = PathBuf::from(p);
                }
            }
            "--takeover" => takeover = true,
            _ => {}
        }
    }
    (data_dir, takeover)
}

fn main() {
    let (data_dir, takeover) = parse_args();
    desk_native::paths::set_data_dir(data_dir);
    #[cfg(windows)]
    {
        if let Err(e) = desk_native::host::run_shell(takeover) {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = takeover;
        eprintln!("desk-native is Windows-only");
        std::process::exit(1);
    }
}

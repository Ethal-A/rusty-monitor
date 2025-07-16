use core::panic;
use std::env::current_exe;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;

fn main() -> io::Result<()> {
    // Get the directory of the executable and use that to get the monitor configuration
    let mut config_path: PathBuf = match current_exe() {
        Ok(exe_path) => exe_path,
        Err(e) => panic!("Failed to get current directory path: {}", e),
    };
    config_path.set_file_name("monitor_config.txt");

    // Read the content of the configuration
    let config_file: File = File::open(config_path)?;
    let mut reader: BufReader<File> = BufReader::new(config_file);
    let mut buffer: String = String::new();
    reader.read_line(&mut buffer)?;

    // Print line read
    println!("Line read: {}", buffer);

    Ok(())
}

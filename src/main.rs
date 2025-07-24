use core::panic;
use std::env::current_exe;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: String
}

/// Create a monitoring configuration file at `file_path`
fn create_monitor_config(file_path: &str) -> File {
    // Ensure the file does not currently exist
    let file_exists: bool = match Path::new(file_path).try_exists() { // TODO: replace with expect
        Ok(res) => res,
        Err(err) => panic!("Error when checking if {} exists. \nError: {}", file_path, err),
    };
    if file_exists {
        panic!("File at {} already exits.", file_path);
    }

    // Create and write default configuration to file
    let mut file: File = File::create(file_path)
        .expect(format!("Unable to create create configuration file at {}", "file_path").as_str());
    let default_config: Config = Config { to_monitor: "path/to/file".to_string() };
    let _ = file.write_all(serde_json::to_string(&default_config).unwrap().as_bytes());

    return file;
}

fn main() -> io::Result<()> {
    // Get the directory of the executable and use that to get the monitor configuration
    let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");

    config_path.set_file_name("monitor_config");
    config_path.set_extension(".txt");

    create_monitor_config(config_path.to_str().unwrap());

    // // Read the content of the configuration
    // let config_file: File = File::open(config_path)?;
    // let mut reader: BufReader<File> = BufReader::new(config_file);
    // let mut buffer: String = String::new();
    // reader.read_line(&mut buffer)?;

    // // Print line read
    // println!("Line read: {}", buffer);

    Ok(())
}

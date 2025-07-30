use core::panic;
use std::env::current_exe;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: String
}

struct FileData {
    path: PathBuf,
    data: String,
    sha_256_hash: String
}

/// Create a monitoring configuration file at `file_path`
fn create_monitor_config(file_path: &str) -> File {
    // Ensure the file does not currently exist
    if Path::new(file_path).exists() {
        panic!("File at {} already exits.", file_path);
    }

    // Create and write default configuration to file
    let mut file: File = File::create(file_path)
        .expect(format!("Unable to create create configuration file at {}", "file_path").as_str());
    let default_config: Config = Config { to_monitor: "path/to/file".to_string() };
    let _ = file.write_all(serde_json::to_string(&default_config).unwrap().as_bytes());

    return file;
}

/// Reads the content of a file at `path` and returns `FileData`
fn get_file_data(path: &Path) -> io::Result<FileData> {
    // TODO: figure out a way to handle an invalid path without dying.
    let data: String = fs::read_to_string(path).expect("path either does not exist or cannot be reached");
    let hash: String = sha256::digest(&data);
    return Ok(
        FileData { path: path.to_path_buf(), data: data, sha_256_hash: hash }
    );
}

fn main() -> io::Result<()> {
    // Get the directory of the executable and use that to get the monitor configuration
    let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");

    config_path.set_file_name("monitor_config");
    config_path.set_extension("txt");

    // Testing:
    // create_monitor_config(config_path.to_str().unwrap());
    // print!("{}", get_file_data(config_path.as_path()).expect("error").data);

    Ok(())
}

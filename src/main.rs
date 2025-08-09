use core::panic;
use std::env::current_exe;
use std::fs::{self, read_to_string, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: Vec<String>
}

struct FileData {
    path: PathBuf,
    data: String,
}
impl FileData {
    fn get_hash(&self) -> String {
        sha256::digest(self.data.clone())
    }
}

/// Represents a monitor that reads the content of files as they update
struct FileMonitor {
    files: Vec<FileData>
}
impl FileMonitor {
    pub fn new() -> Self {
        Self {
            files: Vec::new()
        }
    }

    /// Reads the content of `path` and stores it as `FileData`
    fn read_file(&mut self, path: &Path) {
        let file_data: FileData = get_file_data(path);
        self.files.push(file_data);
    }
}

/// Reads the content of a file at `path` and returns `FileData`
fn get_file_data(path: &Path) -> FileData {
    // TODO: figure out a way to handle an invalid path without dying.
    let data: String = fs::read_to_string(path).expect("Path either does not exist or cannot be reached");
    return FileData { path: path.to_path_buf(), data: data };
}

fn main() -> io::Result<()> {
    // Get the directory of the executable and use that to get the monitor configuration
    let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");
    config_path.set_file_name("monitor_config");
    config_path.set_extension("txt");

    let config_info: String = fs::read_to_string(config_path).expect("Failed to read configuration file - ensure JSON format and that paths are unix-style");
    let to_monitor: Vec<String> = serde_json::from_str::<Config>(config_info.as_str())
        .expect("Failed to deseralise configuration file. Please check that the format is correct").to_monitor;

    // TEST: Read file contents
    let mut monitor: FileMonitor = FileMonitor::new();
    for path in to_monitor.iter() {
        monitor.read_file(Path::new(path));
    }

    Ok(())
}

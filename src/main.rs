use std::env::current_exe;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::forwarder::Forwarder;
use crate::forwarder::TargetFile;
mod forwarder;

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: Vec<PathBuf>
}

fn main() -> io::Result<()> {
    // Get the directory of the executable and use that to get the monitor configuration
    let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");
    config_path.set_file_name("monitor_config");
    config_path.set_extension("txt");

    let config_info: String = fs::read_to_string(config_path).expect("Failed to read configuration file - ensure JSON format and that paths are unix-style");
    let to_monitor: Vec<PathBuf> = serde_json::from_str::<Config>(config_info.as_str())
        .expect("Failed to deseralise configuration file. Please check that the format is correct").to_monitor;

    let mut forwarder = Forwarder::new();
    for path_buf in to_monitor {
        match forwarder.add_monitoring_of(TargetFile::new(path_buf.clone())) {
            Ok(()) => (),
            Err(err) => eprint!("Unable to monitor file at path {:?}: {}", path_buf, err)
        }
    }
    
    loop {
        forwarder.fill_send_queue();
        let pop = forwarder.pop_send_queue();
        if !pop.is_none() {
            println!("New content:\n{:?}", pop);
        }
    }
}

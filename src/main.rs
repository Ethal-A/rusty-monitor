use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::{
    env::current_exe,
    fs,
    io,
    path::PathBuf,
    env,
};
use crate::forwarder::Forwarder;
use crate::forwarder::TargetFile;
use crate::listener::listen;
mod forwarder;
mod listener;

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: Vec<PathBuf>,
}

fn main() -> io::Result<()> {
    // Take in arguments and use them to determine if the program should listen or send
    // The default is to send
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 && args[1] == "listen" { // TODO: Handle better
        let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 8000);
        let mut path_buf = PathBuf::new();
        path_buf.push("listener"); // TODO: Allow user to provide their own path
        if let Err(err) = listen(socket, &path_buf) {
            eprint!("An error occurred whilst attempting to listen on socket {} and storing incoming data at {}: {} ", socket, path_buf.display(), err);
        }
    } else {
        // Get the directory of the executable and use that to get the monitor configuration
        let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");
        config_path.set_file_name("monitor_config");
        config_path.set_extension("json");

        let config_info: String = fs::read_to_string(config_path).expect(
            "Failed to read configuration file (monitor_config.json) - ensure JSON format and that paths are unix-style",
        );
        let to_monitor: Vec<PathBuf> = serde_json::from_str::<Config>(config_info.as_str())
            .expect("Failed to deseralise configuration file. Please check that the format is correct")
            .to_monitor;

        let mut forwarder = Forwarder::new();
        for path_buf in to_monitor {
            let _ = forwarder
                .add_monitoring_of(TargetFile::new(path_buf.clone()))
                .map_err(|err| eprint!("Unable to monitor file at path {:?}: {}", path_buf, err));
        }

        let target_address = "localhost:8000".to_string();
        loop {
            forwarder.fill_send_queue();
            match forwarder.pop_and_send(target_address.clone()) {
                Ok(success) => {
                    if success {
                        println!("Sent data successfully");
                    }
                },            
                Err(err) => eprintln!("Failed to send data to {} with error: {}", target_address, err)
            };
        }
    }

    return Ok(());
}

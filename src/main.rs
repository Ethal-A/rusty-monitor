use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{BufReader, BufWriter, Read};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::{
    env::current_exe,
    fs,
    io,
    path::PathBuf,
    env,
};
use clap::{ArgAction, Parser};
use crate::forwarder::Forwarder;
use crate::forwarder::TargetFile;
use crate::listener::listen;
mod forwarder;
mod listener;

#[derive(Serialize, Deserialize)]
struct Config {
    to_monitor: Vec<PathBuf>,
}

#[derive(Parser, Debug)]
#[command(version, long_about = None)]
struct Args {
    /// Specify what port to listen on if listen mode is or what port to send to otherwise
    #[arg(short, long, default_value_t=8000)]
    port: u16,

    /// Whether to monitor files and send or listen for incoming traffic.
    /// 
    /// Default is to monitor.
    #[arg(short, long, default_value_t=false)]
    listener: bool,

    /// Path to directory where metadata and incoming files should be stored
    /// 
    /// Only used when listener mode is enabled
    #[arg(short, long, default_value="listener")]
    store: PathBuf,

    /// Specify what IP address to send to when in monitor mode
    /// 
    /// Only used when in monitor mode
    /// 
    /// Will default to the loop back address
    #[arg(short, long, default_value_t=IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)))]
    ip: IpAddr,

    /// Only metadata mode for sending only information about the files modified without the files themselves
    /// 
    /// Only used when in monitor mode.
    #[arg(short, long, action=ArgAction::SetFalse)]
    meta_only: bool,

    /// Add file path to list of files to be monitored
    /// 
    /// No other arguments will be processed
    /// 
    /// The program will stop after updating the monitoring configuration
    #[arg(short, long)]
    add_monitoring: Option<PathBuf>,

    /// Path to the monitoring configuration
    /// 
    /// Only when listener mode is enabled
    #[arg(short, long, default_value="monitor_config.json")]
    config: PathBuf,

    /// Generate a default monitoring configuration at the same location as the executable
    /// 
    /// No other arguments will be processed and the existing configuration will be overwritten
    /// 
    /// The program will stop after updating the monitoring configuration
    #[arg(short, long, action=ArgAction::SetFalse)]
    gen_config: bool,
}

/// Generates a monitoring configuration file at `path_to_config`
fn generate_config(path_to_config: &PathBuf, monitoring_config: &Config) -> io::Result<()> {
    let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(path_to_config)?;
    let buf_writer = BufWriter::new(file);
    serde_json::to_writer(buf_writer, monitoring_config)?;
    return Ok(());
}

/// Reads and deserializes the monitoring configuration file at `path_to_config`
fn get_monitoring_config(path_to_config: &PathBuf) -> io::Result<Config> {
    // Open the file and attempt to read from it
    let file = fs::OpenOptions::new()
            .read(true)
            .open(path_to_config)?;
    
    let mut content = Vec::new();
    BufReader::new(file).read_to_end(&mut content)?;

    // Deserialize the content
    let to_monitor = serde_json::from_slice::<Config>(&content)?;
    return Ok(to_monitor);
}

fn main() -> io::Result<()> {
    let args = Args::parse();

    // Generate monitoring configuration if requested
    if !args.gen_config {
        generate_config(&args.config)?;
        return Ok(());
    }

    // Deserialize the mmonitoring configuration
    let mut monitoring_config = match get_monitoring_config(&args.config) {
        Ok(monitoring_config) => monitoring_config,
        Err(err) => {
            panic!("Error occurred whilst trying to read monitoring configuration at {:?}: {}\nConsider using the --gen-config to generate the configuration if it does not exist", &args.config, err)
        }
    };

    // Add additional monitoring if requested
    if args.add_monitoring.is_some() {
        monitoring_config.to_monitor.push(args.add_monitoring);

    }

    return Ok(());
}

// fn main() -> io::Result<()> {
//     // Take in arguments and use them to determine if the program should listen or send
//     // The default is to send
//     let args: Vec<String> = env::args().collect();
//     if args.len() > 1 && args[1] == "listen" { // TODO: Handle better
//         let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 8000);
//         let mut path_buf = PathBuf::new();
//         path_buf.push("listener"); // TODO: Allow user to provide their own path
//         if let Err(err) = listen(socket, &path_buf) {
//             eprint!("An error occurred whilst attempting to listen on socket {} and storing incoming data at {}: {} ", socket, path_buf.display(), err);
//         }
//     } else {
//         // Get the directory of the executable and use that to get the monitor configuration
//         let mut config_path: PathBuf = current_exe().expect("Failed to get current directory path");
//         config_path.set_file_name("monitor_config");
//         config_path.set_extension("json");

//         let config_info: String = fs::read_to_string(config_path).expect(
//             "Failed to read configuration file (monitor_config.json) - ensure JSON format and that paths are unix-style",
//         );
//         let to_monitor: Vec<PathBuf> = serde_json::from_str::<Config>(config_info.as_str())
//             .expect("Failed to deseralise configuration file. Please check that the format is correct")
//             .to_monitor;

//         let mut forwarder = Forwarder::new();
//         for path_buf in to_monitor {
//             let _ = forwarder
//                 .add_monitoring_of(TargetFile::new(path_buf.clone()))
//                 .map_err(|err| eprint!("Unable to monitor file at path {:?}: {}", path_buf, err));
//         }

//         let target_address = "localhost:8000".to_string();
//         loop {
//             forwarder.fill_send_queue();
//             match forwarder.pop_and_send(target_address.clone()) {
//                 Ok(success) => {
//                     if success {
//                         println!("Sent data successfully");
//                     }
//                 },            
//                 Err(err) => eprintln!("Failed to send data to {} with error: {}", target_address, err)
//             };
//         }
//     }

//     return Ok(());
// }

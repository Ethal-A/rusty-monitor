use std::{
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
};

use clap::{ArgAction, Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(author, version, long_about = None)]
pub struct RustyMonitorArgs {
    #[clap(subcommand)]
    pub mode: Mode,

    /// Path to the configuration
    #[arg(short, long, default_value = "rusty_monitor_config.json")]
    pub config: PathBuf,

    /// No configuration file (must provide all necessary arguments)
    #[arg(short, long, action=ArgAction::SetTrue)]
    pub no_config: bool,
}

#[derive(Debug, Subcommand)]
pub enum Mode {
    /// Monitor and send file data
    Monitor(Monitor),

    /// Listen for and store file data
    Listen(Listen),

    /// Configure the program
    Config(Config),
}

#[derive(Debug, Args)]
pub struct Monitor {
    /// Specify what IP address to send to when in monitor mode
    #[arg(short, long)]
    pub ip: Option<IpAddr>,

    /// Specify what port to send to
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Only metadata mode for sending only information about the files modified without the files themselves
    #[arg(short='o', long, action=ArgAction::SetTrue)]
    pub meta_only: Option<bool>,

    /// List of paths to monitor
    #[arg(short, long, num_args=1..)]
    pub monitor: Option<Vec<PathBuf>>,
}

/// Provides default values which can be used elsewhere
impl Monitor {
    pub const DEFAULT_IP: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
    pub const DEFAULT_PORT: u16 = 8000;
    pub const DEFAULT_META_ONLY: bool = false;
}

#[derive(Debug, Args)]
pub struct Listen {
    /// Specify what port to listen on
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Path to directory where metadata and incoming files should be stored
    #[arg(short, long)]
    pub storage: Option<PathBuf>,
}

impl Listen {
    pub const DEFAULT_PORT: u16 = 8000;
    pub const DEFAULT_STORAGE: &str = "listener";
}

#[derive(Debug, Args)]
pub struct Config {
    #[clap(subcommand)]
    pub config_command: ConfigCommand
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Generate a default monitoring configuration (will overwrite existing configuration)
    Create(Create),

    /// Modify an existing configuration
    Modify(Modify)
}

#[derive(Debug, Args)]
pub struct Create {
    /// Specify a default port to send to when in monitor mode and receive from when in listen mode
    #[arg(short, long, default_value_t = 8000)] // TODO: implement but make sure that if port is specified as an argument, it overwrites this
    pub port: u16,

    /// Specify a default IP address to send to when in monitor mode
    #[arg(short, long, default_value_t=IpAddr::V4(Ipv4Addr::LOCALHOST))] // TODO: implement but make sure that if ip is specified as an argument, it overwrites this
    pub ip: IpAddr,

    /// Only the metadata of the file should be sent to the listener by the monitor
    #[arg(short, long, default_value_t=false)]
    pub meta_only: bool,

    /// Specify a default path to the directory where received data is stored
    #[arg(short, long, default_value = "listener")]
    pub storage: PathBuf,
}

#[derive(Debug, Args)]
#[group(required=true)]
pub struct Modify { // TODO: print current configuration if no arguments are provided
    /// Add file path to list of files to be monitored
    #[arg(short, long)]
    pub add_monitoring: Option<PathBuf>, // TODO: make list and handle the list

    /// Remove file path from the list of files to be monitored
    #[arg(short, long)]
    pub remove_monitoring: Option<PathBuf>, // TODO: make list and handle the list

    /// Specify a default port to send to when in monitor mode and receive from when in listen mode
    #[arg(short, long)] // TODO: implement but make sure that if port is specified as an argument, it overwrites this
    pub port: Option<u16>,

    /// Specify a default IP address to send to when in monitor mode
    #[arg(short, long)]
    pub ip: Option<IpAddr>,

    /// Only the metadata of the file should be sent to the listener by the monitor
    #[arg(short, long)]
    pub meta_only: Option<bool>,

    /// Specify a default path to the directory where received data is stored
    #[arg(short, long)] // TODO: implement (listener should use this value)
    pub storage: Option<PathBuf>,
}
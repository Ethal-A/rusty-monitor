use std::{
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
};

use clap::{ArgAction, Args, Parser, Subcommand};

use crate::forwarder::MonitoredFile;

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

    /// The millisecond delay between checks of the file size up to the file change checker limit to ensure it has stopped updating
    #[arg(short='e', long)]
    pub file_change_checker_ms: Option<u64>,

    /// The number of times the file size will be checked to ensure the file has stopped updating, if the file is still updating the monitor will return to the file later
    #[arg(short='l', long)]
    pub file_change_checker_limit: Option<u64>,

    /// The buffer size in bytes used by either monitor or listen mode to determine how much of the file data will be read into memory and sent or stored at any one time - does not need to be the same between monitor and listener
    #[arg(short, long)]
    pub buffer_size_bytes: Option<usize>,

    /// How much of a delay (in milliseconds) between reading and sending the next buffer size (useful in combination with buffer size to limit bandwidth usage)
    #[arg(short='d', long)]
    pub sending_delay_ms: Option<u64>,

    /// The path to the certificate for TLS encryption
    #[arg(short, long, default_value = None)]
    pub certificate: Option<PathBuf>,
}

/// Provides default values which can be used elsewhere
impl Monitor {
    pub const DEFAULT_IP: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
    pub const DEFAULT_PORT: u16 = 8000;
    pub const DEFAULT_META_ONLY: bool = false;
    pub const DEFAILT_FILE_CHANGE_CHECKER_MS: u64 = 100;
    pub const DEFAULT_FILE_CHANGE_CHECKER_LIMIT: u64 = 30;
    pub const DEFAULT_SENDING_BUFFER_SIZE_BYTES: usize = 64 * 1024;
    pub const DEFAULT_SENDING_DELAY_MS: Option<u64> = None;
    pub const DEFAULT_MONITORING_LIST: Vec<MonitoredFile> = Vec::new();
    pub const DEFAULT_CERTIFICATE: Option<PathBuf> = None;
    pub const DEFAULT_CLIENT_CERTIFICATE_CONFIG: Option<rustls::ClientConfig> = None;
}

#[derive(Debug, Args)]
pub struct Listen {
    /// Specify what port to listen on
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Path to directory where metadata and incoming files should be stored
    #[arg(short, long)]
    pub storage: Option<PathBuf>,

    /// The buffer size in bytes used by either monitor or listen mode to determine how much of the file data will be read into memory and sent or stored at any one time - does not need to be the same between monitor and listener
    #[arg(short, long)]
    pub buffer_size_bytes: Option<usize>,

    #[clap(flatten)]
    pub listen_tls: Option<ListenTls>,
}

#[derive(Debug, Args)]
pub struct ListenTls {
    /// The path to the certificate for TLS encryption
    #[arg(short, long, default_value = None)]
    pub certificate: PathBuf,

    /// The path to the private key for TLS encryption
    #[arg(short, long, default_value = None)]
    pub key: PathBuf,
}

impl Listen {
    pub const DEFAULT_PORT: u16 = 8000;
    pub const DEFAULT_STORAGE: &str = "listener";
    pub const DEFAULT_RECEIVING_BUFFER_SIZE_BYTES: usize = 64 * 1024; // 64KB
    pub const DEFAULT_CERTIFICATE: Option<PathBuf> = None;
    pub const DEFAULT_KEY: Option<PathBuf> = None;
    pub const DEFAULT_SERVER_CERTIFICATE_CONFIG: Option<rustls::ServerConfig> = None;
}

#[derive(Debug, Args)]
pub struct Config {
    #[clap(subcommand)]
    pub config_command: ConfigCommand,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Generate a default monitoring configuration (will overwrite existing configuration)
    Create(Create),

    /// Modify an existing configuration
    Modify(Modify),

    /// Generate TLS certificates for encrypted communication
    GenCert(GenCert),
}

#[derive(Debug, Args)]
pub struct Create {
    /// Specify a default port to send to when in monitor mode and receive from when in listen mode
    #[arg(short, long, default_value_t = Listen::DEFAULT_PORT)]
    pub port: u16,

    /// Specify a default IP address to send to when in monitor mode
    #[arg(short, long, default_value_t=IpAddr::V4(Ipv4Addr::LOCALHOST))]
    pub ip: IpAddr,

    /// Only the metadata of the file should be sent to the listener by the monitor
    #[arg(short='o', long, default_value_t=Monitor::DEFAULT_META_ONLY)]
    pub meta_only: bool,

    /// The path to the directory where received data is stored
    #[arg(short, long, default_value = Listen::DEFAULT_STORAGE)]
    pub storage: PathBuf,

    /// The millisecond delay between checks of the file size up to the file change checker limit to ensure it has stopped updating
    #[arg(short='e', long, default_value_t = Monitor::DEFAILT_FILE_CHANGE_CHECKER_MS)]
    pub file_change_checker_ms: u64,

    /// The number of times the file size will be checked to ensure the file has stopped updating, if the file is still updating the monitor will return to the file later
    #[arg(short='l', long, default_value_t = Monitor::DEFAULT_FILE_CHANGE_CHECKER_LIMIT)]
    pub file_change_checker_limit: u64,

    /// The buffer size in bytes used by either monitor or listen mode to determine how much of the file data will be read into memory and sent or stored at any one time - does not need to be the same between monitor and listener
    #[arg(short, long, default_value_t = Monitor::DEFAULT_SENDING_BUFFER_SIZE_BYTES)]
    pub buffer_size_bytes: usize,

    /// List of paths to monitor
    #[arg(short='d', long)]
    pub sending_delay_ms: Option<u64>,

    /// List of paths to monitor
    #[arg(short, long, num_args=1.., default_values=Vec::<String>::new())]
    pub monitor: Vec<PathBuf>,

    /// The path to the certificate for TLS encryption
    #[arg(short, long, default_value = None)]
    pub certificate: Option<PathBuf>,

    /// The path to the private key for TLS encryption (required for only the listener)
    #[arg(short, long, default_value = None)]
    pub key: Option<PathBuf>,
}

#[derive(Debug, Args)]
#[group(required=true)]
pub struct Modify {
    /// List of file paths to add to the list of files to be monitored
    #[arg(short, long, num_args=1..)]
    pub add_monitoring: Option<Vec<PathBuf>>,

    /// List of file paths to remove from the list of files to be monitored
    #[arg(short, long, num_args=1..)]
    pub remove_monitoring: Option<Vec<PathBuf>>,

    /// Specify a default port to send to when in monitor mode and receive from when in listen mode
    #[arg(short, long)]
    pub port: Option<u16>,

    /// Specify a default IP address to send to when in monitor mode
    #[arg(short, long)]
    pub ip: Option<IpAddr>,

    /// Only the metadata of the file should be sent to the listener by the monitor
    #[arg(short='o', long)]
    pub meta_only: Option<bool>,

    /// Specify a default path to the directory where received data is stored
    #[arg(short, long)]
    pub storage: Option<PathBuf>,

    /// The millisecond delay between checks of the file size up to the file change checker limit to ensure it has stopped updating
    #[arg(short='e', long)]
    pub file_change_checker_ms: Option<u64>,

    /// The number of times the file size will be checked to ensure the file has stopped updating, if the file is still updating the monitor will return to the file later
    #[arg(short='l', long)]
    pub file_change_checker_limit: Option<u64>,

    /// The buffer size in bytes used by either monitor or listen mode to determine how much of the file data will be read into memory and sent or stored at any one time - does not need to be the same between monitor and listener
    #[arg(short, long)]
    pub buffer_size_bytes: Option<usize>,

    /// How much of a delay (in milliseconds) between reading and sending the next buffer size (useful in combination with buffer size to limit bandwidth usage)
    #[arg(short='d', long)]
    pub sending_delay_ms: Option<u64>,

    /// The path to the certificate for TLS encryption
    #[arg(short, long, default_value = None)]
    pub certificate: Option<PathBuf>,

    /// The path to the private key for TLS encryption (required for only the listener)
    #[arg(short, long, default_value = None)]
    pub key: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct GenCert {
    /// Path to the certificate to be generated
    #[arg(short, long, default_value = "listener.crt")]
    pub cert: PathBuf,

    /// Path to the signing key to be generated
    #[arg(short, long, default_value = "listener.key")]
    pub key: PathBuf,

    /// List of subject alternative names
    #[arg(short, long, default_values_t = vec!["localhost".to_string(), "127.0.0.1".to_string()])]
    pub sans: Vec<String>,
}
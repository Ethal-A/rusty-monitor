use clap::Parser;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use crate::forwarder::{Forwarder, ForwarderConfig, TargetFile};
use crate::listener::listen;
use rusty_monitor::{RustyMonitorConfig, RustyMonitorConfigModification, create_config, get_config, modify_config};
use rusty_monitor_args::*;
mod rusty_monitor_args;
mod forwarder;
mod listener;

fn main() -> io::Result<()> {
    let args = RustyMonitorArgs::parse();

    println!("{:?}", &args);

    // Check that config exists or is being created
    if let Mode::Config(ref config) = args.mode && let ConfigCommand::Create(_) = config.config_command {
        // Configuration is being generated, continue
    } else if !args.no_config && !args.config.exists() {
        // Preferrably this would be a singular condition checking if the commands passed are not 'config create' and if the configuration does not exist or is in no configuration mode, however, I am not sure how to do this nor can I find a way that rust allows this easily without nested match operations
        panic!("Configuration does not exist or could not be found. Use \n\t--config\n to specify the path to the configuration or\n\tconfig create\n to generate a configuration file (can be combined with --config to specify a location for the configuration and a file name)")
    }

    match args.mode {
        Mode::Config(config_args) => {
            match config_args.config_command {
                // Create a new configuration file
                ConfigCommand::Create(create_args) => {
                    create_config(&RustyMonitorConfig {
                        ip: create_args.ip,
                        port: create_args.port,
                        storage: create_args.storage,
                        monitor: Vec::new()
                    }, &args.config)?;
                    return Ok(());
                },

                // Modify the existing configuration 
                ConfigCommand::Modify(modify_args) => {
                    create_config(  // Reuse the create configuration function
                        &modify_config(
                            &get_config(&args.config)?,   // Get the existing configuration
                             &RustyMonitorConfigModification {
                                ip: modify_args.ip,
                                port: modify_args.port,
                                storage: modify_args.storage,
                                add_monitoring: modify_args.add_monitoring,
                                remove_monitoring: modify_args.remove_monitoring
                            }),
                        &args.config)?;
                    return Ok(());
                }
            }
        },
        Mode::Monitor(monitor_args) => {
            // Configuration preference are arguments > configuration file > default
            let mut forwarder_config = ForwarderConfig {
                ip: Monitor::DEFAULT_IP,
                port: Monitor::DEFAULT_PORT,
                meta_only: Monitor::DEFAULT_META_ONLY,
                monitor: Vec::new(),
            };

            // Apply configuration file if relevant
            if !args.no_config {
                let config_file_content = get_config(&args.config)?;
                forwarder_config.ip = config_file_content.ip;
                forwarder_config.port = config_file_content.port;
                // forwarder_config.meta_only = config_file_content.meta_only;
                forwarder_config.monitor = config_file_content.monitor.iter().map(|path_buf| TargetFile::new(PathBuf::from(path_buf))).collect();
            }

            // Apply arguments if relevant
            forwarder_config.ip = if let Some(ip) = monitor_args.ip { ip } else { forwarder_config.ip };
            forwarder_config.port = if let Some(port) = monitor_args.port { port } else { forwarder_config.port };
            forwarder_config.meta_only = if let Some(meta_only) = monitor_args.meta_only { meta_only } else { forwarder_config.meta_only };
            forwarder_config.monitor = if let Some(monitor) = monitor_args.monitor
                { monitor.iter().map(|path_buf| TargetFile::new(PathBuf::from(path_buf))).collect() } else { forwarder_config.monitor };

            // Setup forwarder to monitor the files provided
            let mut forwarder = Forwarder::from(forwarder_config);

            // Infinite loop monitoring and forwarding data
            loop {
                forwarder.fill_send_queue();
                forwarder.pop_and_send();
            }
        },
        Mode::Listen(ref listen_args) => { // TODO: Make inputs robust like with forwarder
            // Configuration preference is arguments > configuration file
            let config = get_config(&args.config)?;
            let port = if listen_args.port.is_some() { listen_args.port.unwrap() } else { config.port };
            let storage = if listen_args.storage.is_some() { listen_args.storage.clone().unwrap() } else { config.storage };

            // Begin listening
            if let Err(err) = listen(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0,0,0,0)), port), &storage) {
                panic!("An error occurred whilst attempting to listen on port {} and storing incoming data at {}: {} ", port, storage.display(), err);
            }
        }
    }

    // println!("{:?}", args);

    return Ok(());
}
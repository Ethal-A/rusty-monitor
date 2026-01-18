use clap::Parser;
use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use rusty_monitor::{RustyMonitorConfig, RustyMonitorConfigModification, create_config, get_config, modify_config};
use rusty_monitor_args::*;

use crate::listener2::{Listener, ListenerConfig};
use crate::monitor2::{Forwarder, ForwarderConfig, MonitoredFile};
mod rusty_monitor_args;
mod monitor2;
mod listener2;

fn main() -> io::Result<()> {
    let args = RustyMonitorArgs::parse();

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
                        meta_only: create_args.meta_only,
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
                                meta_only: modify_args.meta_only,
                                remove_monitoring: modify_args.remove_monitoring
                            }),
                        &args.config)?;
                    return Ok(());
                }
            }
        },
        Mode::Monitor(monitor_args) => {
            // TODO: use argument
            println!("monitor args: {:?}", &monitor_args);

            let mut monitoring_list = Vec::new();
            if monitor_args.monitor.is_some() {
                monitoring_list = monitor_args.monitor.unwrap().iter().map(|path_buf| MonitoredFile::new(path_buf.to_path_buf())).collect();
            }

            println!("monitor list: {:?}", &monitoring_list);

            let forwarder_config = ForwarderConfig {
                ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
                port: 8000,
                meta_only: false,
                file_change_checker_ms: 100,
                file_change_checker_limit: 3 * 10 ^ 3,
                sending_buffer_size_bytes: 64 * 1024,
                monitoring_list: monitoring_list,
            };
            let mut forwarder = Forwarder::form(forwarder_config);

            loop {
                forwarder.fill_send_queue();
                forwarder.process_next_in_queue()?;
            }


            // // Configuration preference are arguments > configuration file > default
            // let mut forwarder_config = ForwarderConfig {
            //     ip: Monitor::DEFAULT_IP,
            //     port: Monitor::DEFAULT_PORT,
            //     meta_only: Monitor::DEFAULT_META_ONLY,
            //     monitor: Vec::new(),
            // };

            // // Apply configuration file if relevant
            // if !args.no_config {
            //     let config_file_content = get_config(&args.config)?;
            //     forwarder_config.ip = config_file_content.ip;
            //     forwarder_config.port = config_file_content.port;
            //     forwarder_config.meta_only = config_file_content.meta_only;
            //     forwarder_config.monitor = config_file_content.monitor.iter().map(|path_buf| TargetFile::new(PathBuf::from(path_buf))).collect();
            // }

            // // Apply arguments if relevant
            // forwarder_config.ip = if let Some(ip) = monitor_args.ip { ip } else { forwarder_config.ip };
            // forwarder_config.port = if let Some(port) = monitor_args.port { port } else { forwarder_config.port };
            // forwarder_config.meta_only = if let Some(meta_only) = monitor_args.meta_only { meta_only } else { forwarder_config.meta_only };
            // forwarder_config.monitor = if let Some(monitor) = monitor_args.monitor
            //     { monitor.iter().map(|path_buf| TargetFile::new(PathBuf::from(path_buf))).collect() } else { forwarder_config.monitor };

            // // Setup forwarder to monitor the files provided
            // let mut forwarder = Forwarder::from(forwarder_config);

            // // Infinite loop monitoring and forwarding data
            // loop {
            //     forwarder.fill_send_queue();
            //     forwarder.pop_and_send();
            // }
        },
        Mode::Listen(ref listen_args) => {
            // TODO: use argument
            let listener_config = ListenerConfig {
                port: 8000,
                storage: PathBuf::from("Listener"),
                receiving_buffer_size_bytes: 64 * 1024,
            };

            let mut listener = Listener::from(listener_config)?;
            loop {
                listener.fill_receive_queue()?;
                listener.process_next_in_queue()?;
            }

            // // Configuration preference are arguments > configuration file > default
            // let mut listener_config = ListenConfig {
            //     port: Listen::DEFAULT_PORT,
            //     storage: PathBuf::from(Listen::DEFAULT_STORAGE),
            // };

            // // Apply configuration file if relevant
            // if !args.no_config {
            //     let config_file_content = get_config(&args.config)?;
            //     listener_config.port = config_file_content.port;
            //     listener_config.storage = config_file_content.storage;
            // }

            // // Apply arguments if relevant
            // listener_config.port = if let Some(port) = listen_args.port { port } else { listener_config.port };
            // listener_config.storage = if let Some(storage) = &listen_args.storage { storage.to_path_buf() } else { listener_config.storage };

            // // Begin listening
            // if let Err(err) = listen(listener_config) {
            //     panic!("An error occurred whilst attempting to listen: {} ", err);
            // }
        }
    }

    return Ok(());
}
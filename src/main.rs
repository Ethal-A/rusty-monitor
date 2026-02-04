use clap::Parser;
use std::io;
use std::path::PathBuf;
use rusty_monitor::{RustyMonitorConfig, RustyMonitorConfigModification, create_config, generate_self_signed_certificate, get_config, modify_config};
use rusty_monitor_args::*;

use crate::listener::{Listener, ListenerConfig};
use crate::forwarder::{Forwarder, ForwarderConfig, MonitoredFile};
mod rusty_monitor_args;
mod forwarder;
mod listener;

fn main() -> io::Result<()> {
    let args = RustyMonitorArgs::parse();

    // Check that config exists or is being created or a certificate is being generated
    if let Mode::Config(ref config) = args.mode {
        if let ConfigCommand::Create(_) = config.config_command {
            // Configuration is being generated, continue
        } else if let ConfigCommand::GenCert(_) = config.config_command {
            // Certificate is being generated, continue
        } else if let ConfigCommand::Modify(_) = config.config_command {
            // Configuration is being modified, check that it exists
            if !args.config.exists() {
                panic!("Error: Configuration does not exist or could not be found. Use \n\t--config\n to specify the path to the configuration or\n\tconfig create\n to generate a configuration file (can be combined with --config to specify a location for the configuration and a file name)")    
            }
        } else {
            // Preferrably this would be a singular condition checking if the commands passed are not 'config create' or `config gen-cert` and if the configuration does not exist or is in no configuration mode, however, I am not sure how to do this nor can I find a way that rust allows this easily without nested match operations
            panic!("Error: Configuration does not exist or could not be found. Use \n\t--config\n to specify the path to the configuration or\n\tconfig create\n to generate a configuration file (can be combined with --config to specify a location for the configuration and a file name)")
        }
    } else if !args.no_config && !args.config.exists() {
        // Preferrably this would be a singular condition checking if the commands passed are not 'config create' or `config gen-cert` and if the configuration does not exist or is in no configuration mode, however, I am not sure how to do this nor can I find a way that rust allows this easily without nested match operations
        panic!("Error: Configuration does not exist or could not be found. Use \n\t--config\n to specify the path to the configuration or\n\tconfig create\n to generate a configuration file (can be combined with --config to specify a location for the configuration and a file name)")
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
                        monitor: create_args.monitor,
                        file_change_checker_ms: create_args.file_change_checker_ms,
                        file_change_checker_limit: create_args.file_change_checker_limit,
                        buffer_size_bytes: create_args.buffer_size_bytes,
                        sending_delay_ms: create_args.sending_delay_ms,
                        certificate: create_args.certificate,
                        key: create_args.key,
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
                                remove_monitoring: modify_args.remove_monitoring,
                                file_change_checker_ms: modify_args.file_change_checker_ms,
                                file_change_checker_limit: modify_args.file_change_checker_limit,
                                buffer_size_bytes: modify_args.buffer_size_bytes,
                                sending_delay_ms: modify_args.sending_delay_ms,
                                certificate: modify_args.certificate,
                                key: modify_args.key,
                            }),
                        &args.config)?;
                    return Ok(());
                },

                // Generate self signed certificate
                ConfigCommand::GenCert(cert_gen_args) => {
                    match generate_self_signed_certificate(&cert_gen_args.cert, &cert_gen_args.key, cert_gen_args.sans) {
                        Ok(_) => (),
                        Err(err) => {
                            match err {
                                rusty_monitor::CertOrIoError::CertError(err) => eprintln!("Error generating self signed certificate and signing key: {}", err),
                                rusty_monitor::CertOrIoError::IoError(err) => eprintln!("Error storing self signed certificate and signing key: {}", err)
                            }
                        }
                    }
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
                file_change_checker_ms: Monitor::DEFAILT_FILE_CHANGE_CHECKER_MS,
                file_change_checker_limit: Monitor::DEFAULT_FILE_CHANGE_CHECKER_LIMIT,
                sending_buffer_size_bytes: Monitor::DEFAULT_SENDING_BUFFER_SIZE_BYTES,
                sending_delay_ms: Monitor::DEFAULT_SENDING_DELAY_MS,
                monitoring_list: Monitor::DEFAULT_MONITORING_LIST,
                certificate: Monitor::DEFAULT_CERTIFICATE,
                client_certificate_config: Monitor::DEFAULT_CLIENT_CERTIFICATE_CONFIG,
            };

            // Apply configuration file if relevant
            if !args.no_config {
                let config_file_content = get_config(&args.config)?;
                forwarder_config.ip = config_file_content.ip;
                forwarder_config.port = config_file_content.port;
                forwarder_config.meta_only = config_file_content.meta_only;
                forwarder_config.monitoring_list = config_file_content.monitor.iter().map(|path_buf| MonitoredFile::new(PathBuf::from(path_buf))).collect();
                forwarder_config.file_change_checker_ms = config_file_content.file_change_checker_ms;
                forwarder_config.file_change_checker_limit = config_file_content.file_change_checker_limit;
                forwarder_config.sending_buffer_size_bytes = config_file_content.buffer_size_bytes;
                forwarder_config.sending_delay_ms = config_file_content.sending_delay_ms;
                forwarder_config.certificate = config_file_content.certificate;
            }

            // Apply arguments if relevant
            forwarder_config.ip = if let Some(ip) = monitor_args.ip { ip } else { forwarder_config.ip };
            forwarder_config.port = if let Some(port) = monitor_args.port { port } else { forwarder_config.port };
            forwarder_config.meta_only = if let Some(meta_only) = monitor_args.meta_only { meta_only } else { forwarder_config.meta_only };
            forwarder_config.monitoring_list = if let Some(monitor) = monitor_args.monitor
                { monitor.iter().map(|path_buf| MonitoredFile::new(PathBuf::from(path_buf))).collect() } else { forwarder_config.monitoring_list };
            forwarder_config.file_change_checker_ms = if let Some(file_change_checker_ms) = monitor_args.file_change_checker_ms { file_change_checker_ms } else { forwarder_config.file_change_checker_ms };
            forwarder_config.file_change_checker_limit = if let Some(file_change_checker_limit) = monitor_args.file_change_checker_limit { file_change_checker_limit } else { forwarder_config.file_change_checker_limit };
            forwarder_config.sending_buffer_size_bytes = if let Some(buffer_size_bytes) = monitor_args.buffer_size_bytes { buffer_size_bytes } else { forwarder_config.sending_buffer_size_bytes };
            forwarder_config.sending_delay_ms = if let Some(sending_delay_ms) = monitor_args.sending_delay_ms { Some(sending_delay_ms) } else { forwarder_config.sending_delay_ms };
            forwarder_config.certificate = if let Some(certificate) = monitor_args.certificate { Some(certificate) } else { forwarder_config.certificate };

            // Setup forwarder to monitor the files provided
            let mut forwarder = match Forwarder::form(forwarder_config) {
                Ok(forwarder) => forwarder,
                Err(err) => {
                    panic!("Error retrieving certificate details for TLS encryption: {}", err); // Only cause of a possible error (although I prefer that the details of the error be provided by the function that raises the error)
                },
            };

            // Enter infinite loop of monitoring the files
            loop {
                forwarder.fill_send_queue();
                forwarder.process_next_in_queue();
            }
        },
        Mode::Listen(listen_args) => {
            // Configuration preference are arguments > configuration file > default
            let mut listener_config = ListenerConfig {
                port: Listen::DEFAULT_PORT,
                storage: PathBuf::from(Listen::DEFAULT_STORAGE),
                receiving_buffer_size_bytes: Listen::DEFAULT_RECEIVING_BUFFER_SIZE_BYTES,
                certificate: Listen::DEFAULT_CERTIFICATE,
                key: Listen::DEFAULT_KEY,
                server_certificate_config: Listen::DEFAULT_SERVER_CERTIFICATE_CONFIG,
            };

            // Apply configuration file if relevant
            if !args.no_config {
                let config_file_content = get_config(&args.config)?;
                listener_config.port = config_file_content.port;
                listener_config.storage = config_file_content.storage;
                listener_config.receiving_buffer_size_bytes = config_file_content.buffer_size_bytes;
                listener_config.certificate = config_file_content.certificate;
                listener_config.key = config_file_content.key;
            }

            // Apply arguments if relevant
            listener_config.port = if let Some(port) = listen_args.port { port } else { listener_config.port };
            listener_config.storage = if let Some(storage) = &listen_args.storage { storage.to_path_buf() } else { listener_config.storage };
            listener_config.receiving_buffer_size_bytes = if let Some(buffer_size_bytes) = listen_args.buffer_size_bytes { buffer_size_bytes } else { listener_config.receiving_buffer_size_bytes };
            listener_config.certificate = if let Some(listen_tls) = &listen_args.listen_tls { Some(listen_tls.certificate.clone()) } else { listener_config.certificate };
            listener_config.key = if let Some(listen_tls) = &listen_args.listen_tls { Some(listen_tls.key.clone()) } else { listener_config.key };

            // Setup listener to receive incoming transfers of data
            let mut listener = match Listener::from(listener_config) {
                Ok(listener) => listener,
                Err(err) => {
                    panic!("Error occurred whilst creating listener: {}", err);
                },
            };

            // Enter infinite loop of listening and processing incoming connections
            loop {
                listener.fill_receive_queue();
                listener.process_next_in_queue();
            }
        }
    }
}
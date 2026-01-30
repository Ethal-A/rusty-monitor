use std::{fs::{self, OpenOptions}, io::{self, BufRead, BufReader, Read, Write}, net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener}, path::PathBuf, time::Duration};

use chrono::{DateTime, Utc};
use indicatif::{ProgressBar, ProgressStyle};
use rusty_monitor::{FileDetails, PemRustLsOrIoError, StreamWrapper, get_server_config};
use serde::Serialize;

const METADATA_FILE_NAME: &str = "metadata.csv";
const RECEIVING_FILE_EXTENSION: &str = "part";
const FIRST_BYTE_IN_TLS_ENCRYPTION: u8 = 0x16;

/// This struct represents metadata and other information (such as whether only the metadata was sent)
/// about the file that is being sent and stored.
#[derive(Serialize)]
pub struct MetdataRow {
    #[serde(rename = "Hostname")]
    pub hostname: String,
    #[serde(rename = "Relative File Path (From Host)")]
    pub file_path: PathBuf,
    #[serde(rename = "File Name")]
    pub file_name: PathBuf,
    #[serde(rename = "File Size (Bytes)")]
    pub file_size: u64,
    #[serde(rename = "Created Timestamp")]
    pub file_created_time: String,
    #[serde(rename = "Modified Timestamp")]
    pub file_last_modified_time: String,
    #[serde(rename = "Accessed Timestamp")]
    pub file_last_accessed_time: String,
    #[serde(rename = "Meta Only")]
    pub meta_only: bool,                        // It is important to include this to let the listener know if it should expect file data
}

/// Configuration of the `Listener`
#[derive(Debug)]
pub struct ListenerConfig {
    pub port: u16,
    pub storage: PathBuf,
    pub receiving_buffer_size_bytes: usize,                         // How many bytes of the file will be loaded into memory and written at a time
    pub certificate: Option<PathBuf>,                               // For TLS encryption if a certificate is provided
    pub key: Option<PathBuf>,                                       // For TLS encryption if a private key is provided
    pub server_certificate_config: Option<rustls::ServerConfig>,    // Created from a certificate and private key paths provided
}

pub struct Listener<'a> {
    listener_config: ListenerConfig,
    tcp_listener: TcpListener,
    receive_queue: Vec<(StreamWrapper<'a>, SocketAddr)>,
}

impl Listener<'_> {
    /// Returns an instance of `Listener` from the provided `listen_config`
    /// 
    /// Will attempt to bind the port specified in the `listen_config` provided.
    /// 
    /// Will return an rustls, rustls PEM or IO error if the bind fails, setting the listener to non-blocking fails or
    /// reading and processing the certificate and private key fails.
    pub fn from(listener_config: ListenerConfig) -> Result<Self, PemRustLsOrIoError> {
        // Bind the port provided
        let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0,0,0,0)), listener_config.port);
        let tcp_listener = TcpListener::bind(socket).map_err(|err| PemRustLsOrIoError::IoError(err))?;
        tcp_listener.set_nonblocking(true).map_err(|err| PemRustLsOrIoError::IoError(err))?; // Set the behaviour of the listener to non-blocking so that incoming connections can be queued and handled separately

        // Create listener
        let mut listener = Listener {
            listener_config: listener_config,
            tcp_listener: tcp_listener,
            receive_queue: Vec::new(),
        };

        // Check if certificate and key were provided
        if let Some(ref certificate) = listener.listener_config.certificate {
            if let Some(ref key) = listener.listener_config.key {
                let server_certificate_config = match get_server_config(&certificate, &key) {
                    Ok(server_certificate_config) => server_certificate_config,
                    Err(err) => {
                        return Err(err);    // I noticed that some errors returned are not very informative and if possible, it would be better to provide contextual information here about where the error arose from
                    }
                };

                listener.listener_config.server_certificate_config = Some(server_certificate_config);
            } else {
                return Err(PemRustLsOrIoError::IoError(io::Error::new(io::ErrorKind::NotFound, "certificate provided but key was either was not found or did not exist")));
            }
        }

        return Ok(listener);
    }

    /// Goes through the list of incoming traffic and will fill in the receive queue
    /// with incoming connections that need to be handled.
    /// 
    /// Will return true if successful or there are no incoming connections and false.
    /// if it is unsuccessful.
    pub fn fill_receive_queue(&mut self) -> bool {
        // Go through incoming streams and fill the receive queue
        loop {
            match self.tcp_listener.accept() {
                Ok((stream, socket)) => {
                    // Important to set non-blocking on the stream as otherwise progress bars and user feedback cause blocking events that cause errors
                    if let Err(err) = stream.set_nonblocking(false) {
                        eprintln!("Error occurred whilst setting stream for socket {} to non-blocking (will attempt to shutdown connection): {}", socket, err);
                        if let Err(err) = stream.shutdown(Shutdown::Both) {
                            eprintln!("Error occurred whilst shutting down stream for socket {}: {}", socket, err);
                        }
                        continue;
                    }

                    println!("Receiving connection from {}", socket);

                    // Check if the receiving connection is using TLS encryption
                    let mut single_buf = [0u8, 1];
                    match stream.peek(&mut single_buf) {
                        Ok(_) => {
                            // Handle two problematic scenarios:
                            if self.listener_config.server_certificate_config.is_some() && single_buf[0] != FIRST_BYTE_IN_TLS_ENCRYPTION {          // 1. Listener is using TLS whilst forwarder is not
                                // Problem: Forwarder is not using TLS encryption
                                println!("Connection from {} is not using TLS encryption where as this listener is configured to use TLS encryption, shutting down connection!", socket);
                                if let Err(err) = stream.shutdown(Shutdown::Both) {
                                    eprintln!("Error occurred whilst shutting down stream for socket {}: {}", socket, err);
                                }
                                continue;
                            } else if self.listener_config.server_certificate_config.is_none() && single_buf[0] == FIRST_BYTE_IN_TLS_ENCRYPTION {   // 2. Listener is not using TLS whilst forwarder is
                                println!("Connection from {} is using TLS encryption where as this listener is not configured to use TLS encryption, shutting down connection!", socket);
                                if let Err(err) = stream.shutdown(Shutdown::Both) {
                                    eprintln!("Error occurred whilst shutting down stream for socket {}: {}", socket, err);
                                }
                                continue;
                            }                                                                                                                       // 3 & 4. Listener and forwarder either both use or both do not use TLS encryption - either is not a problem
                        },
                        Err(err) => eprintln!("Failed to determine if connection from {} is using TLS encryption: {}", socket, err),
                    };

                    // Establish TLS encryption if a certificate and private key was provided
                    let stream_wrapper: StreamWrapper;
                    let connection: rustls::ServerConnection;
                    if let Some(server_certificate_config) = &self.listener_config.server_certificate_config {
                        connection = match rustls::ServerConnection::new(std::sync::Arc::new(server_certificate_config.to_owned())) {
                            Ok(connection) => connection,
                            Err(err) => {
                                eprintln!("Error whilst establishing TLS server connection for socket {}: {}", socket, err);
                                continue;
                            }
                        };
                        let stream_owned = rustls::StreamOwned::new(connection, stream);
                        stream_wrapper = StreamWrapper::ServerRustlsStream(stream_owned);
                    } else {
                        stream_wrapper = StreamWrapper::TcpStream(stream);
                    }

                    self.receive_queue.push((stream_wrapper, socket));
                    return true;
                },
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {    // Only possible because listener is set to non-blocking, otherwise this will be an infinite loop
                    return true;
                },
                Err(err) => {
                    println!("Error accepting connection: {}", err);
                    return false;
                }
            }
        }
    }

    /// Will attempt to incrementally read through the provided `reader` using the configured buffer size and
    /// store the content inside the provided `file`.
    /// 
    /// Will return an error if unsuccessful.
    fn read_stream_and_write_file(&self, reader: &mut BufReader<&mut StreamWrapper>, path: &PathBuf, file_size: u64) -> io::Result<()> {
        // Try creating the storage directory if it does not exist
        match path.parent() {
            Some(parent) => {
                if !parent.exists() {
                    fs::create_dir_all(parent)?;
                }
            },
            None => {
                // The parent will not exist if the hostname has not been provided
                eprintln!("Warning: parent directory (the hostname of the sender) is missing from the transferred file {} which may cause unexpected results", path.display());
            }
        }

        // Create a progress bar to provide user feedback
        let progress_bar = ProgressBar::new(file_size)
            .with_message(format!("Receiving and storing {}", path.display()))
            .with_style(
                ProgressStyle::with_template("[{elapsed_precise}] [{bar:50}] {pos}/{len} bytes received: {msg}").unwrap_or(ProgressStyle::default_bar())
                    .progress_chars("##-")
            );

        // Open the file to write to
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&path)?;

        let mut buffer = vec![0_u8; self.listener_config.receiving_buffer_size_bytes];
        let mut bytes_received = 0;
        while bytes_received < file_size {
            let bytes_read = reader.read(&mut buffer)?;
            bytes_received += bytes_read as u64;

            // Handle unexpected end of file
            if bytes_read == 0 {
                return Err(io::Error::new(io::ErrorKind::ConnectionAborted, format!("Unexpected closure of connection before file finished transferring.")));
            }
            
            file.write_all(&buffer[..bytes_read])?;

            // Increment progress bar to provide user feedback
            progress_bar.inc(bytes_read.try_into().unwrap_or(0));
        }
        progress_bar.finish_with_message(format!("Received and stored file {}", path.display()));

        file.flush()?;  // Ensure all data is written from the buffer
        Ok(())
    }

    /// Will attempt to receive and store the file details (metadata) and file itself, returning an error if
    /// unsuccessful.
    /// 
    /// Note that the file data will be sent in the following format (take note of the new line):
    /// 
    /// The sending scheme created is intended to handle large file transfers while avoiding memory exhaustion
    /// for both the server and the client. In this sending scheme the file details for the file is sent first
    /// followed by the file data itself. The client will expect the file data to be of the exact size of the
    /// specified file size in the length provided by the file details. Memory allocated up the buffer size will 
    /// be filled at a time and sent to the client. This will look like the following (note the new line):
    /// {...}\naGVsbG8gd29ybGQ=
    /// 
    /// Where {...} represents the serialized JSON of the file details and </br>
    /// aGVsbG8gd29ybGQ= represents the file data </br>
    /// with a new line between the two.
    fn receive(&self, stream: &mut StreamWrapper, socket: &SocketAddr) -> io::Result<()> {
        // Create the directory to the storage if it does not exist
        if !self.listener_config.storage.exists() {
            fs::create_dir_all(&self.listener_config.storage)?;
        }

        // The spinner is intended to provide user feedback
        let progress_spinner = ProgressBar::new_spinner()
            .with_message(format!("Receiving metadata of from {}", socket))
            .with_style(
                ProgressStyle::with_template("[{elapsed_precise}] {msg}").unwrap_or(ProgressStyle::default_spinner())
            );
        progress_spinner.enable_steady_tick(Duration::from_millis(100));

        // Wrap the stream in a bufferred reader to handle incremental reading
        let mut reader = BufReader::new(stream);

        // Receive and deserialize the file details being sent across first
        let mut file_details_line = String::new();
        reader.read_line(&mut file_details_line)?;
        let file_details = serde_json::from_str::<FileDetails>(&file_details_line)?;

        // Finish the spinner to provide user feedback
        progress_spinner.finish_with_message(format!("Received metadata of {} from {}", file_details.file_path.display(), socket));

        // Receive the rest of the file data, checking if the metadata only is being expected
        let mut successful_writing = false;
        if !file_details.meta_only {
            // Create apath to the file
            let mut path = self.listener_config.storage.clone();
            path.push(&file_details.hostname);           // Store in specific folders for each host
            path.push(&file_details.file_path);
            path.add_extension(RECEIVING_FILE_EXTENSION);    // Indicates that the file being received is partial and still being received (also avoid overwriting existing file if unsuccessful)

            match self.read_stream_and_write_file(&mut reader, &path, file_details.file_size) {
                Ok(_) => {
                    let mut new_path = self.listener_config.storage.clone();
                    new_path.push(&file_details.hostname);           // Store in specific folders for each host
                    new_path.push(&file_details.file_path);

                    match fs::rename(&path, &new_path) {  // Will overwrite existing file
                        Ok(_) => {
                            successful_writing = true;
                        },
                        Err(err) => {
                            eprintln!("Error occurred whilst renaming file from {} to {} resulting in abort of transfer (including metadata): {}", path.display(), new_path.display(), err);
                            fs::remove_file(path)?;
                        }
                    }
                },
                Err(err) => {
                    eprintln!("Error occurred whilst receiving file {} from {} resulting in abort of transfer (including metadata): {}", path.display(), socket, err);
                    fs::remove_file(path)?;
                }
            }
        } else {
            successful_writing = true;
        }

        if successful_writing {
            // The spinner is intended to provide user feedback
            let progress_spinner = ProgressBar::new_spinner()
                .with_message(format!("Storing metadata and renaming partial file of {} from {}", file_details.file_name.display(), socket))
                .with_style(
                    ProgressStyle::with_template("[{elapsed_precise}] {msg}").unwrap_or(ProgressStyle::default_spinner())
                );
            progress_spinner.enable_steady_tick(Duration::from_millis(100));

            // Open the metdata file to write to it
            let mut metdata_file_path = PathBuf::from(&self.listener_config.storage);
            metdata_file_path.push(METADATA_FILE_NAME);
            let metadata_file = OpenOptions::new()
                .create(true)   // Create the file if it does not aleady exist
                .write(true)    // Write to the file
                .append(true)   // Append to the file
                .open(&metdata_file_path)?;

            // Determine if a header is required by checking if the file exists
            let metadata_file_exists = metdata_file_path.exists();
            let does_not_exist_or_is_empty = !metadata_file_exists || (metadata_file_exists && fs::metadata(&metdata_file_path)?.len() == 0); // Must check meta_file_exists when checking emptiness to avoid error using short circuit evaluation
            // Just a side note: the above condition can also be written more succinctly as !(metadata_file_exists && !fs::metadata(&metdata_file_path)?.len() == 0) but this would may be harder to understand.

            // Prepare row to write
            let file_created_time: DateTime<Utc> = file_details.file_created_time.into();
            let file_last_modified_time: DateTime<Utc> = file_details.file_last_modified_time.into();
            let file_last_accessed_time: DateTime<Utc> = file_details.file_last_accessed_time.into();
            let row = MetdataRow {
                hostname: file_details.hostname.clone(),
                file_path: file_details.file_path.clone(),
                file_name: file_details.file_name.clone(),  // Cloned so it can be used in user feedback as part of the progress spinner
                file_size: file_details.file_size.clone(),
                file_created_time: format!("{}", file_created_time.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
                file_last_modified_time: format!("{}", file_last_modified_time.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
                file_last_accessed_time: format!("{}", file_last_accessed_time.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
                meta_only: file_details.meta_only,
            };

            // Write metadata
            let mut metadata_wtr = csv::WriterBuilder::new()
                .has_headers(does_not_exist_or_is_empty)
                .from_writer(metadata_file);
            metadata_wtr.serialize(&row)?;
            metadata_wtr.flush()?;

            // Finish the spinner to provide user feedback
            if file_details.meta_only {
                progress_spinner.finish_with_message(format!("Stored metadata of {} from {}", file_details.file_name.display(), socket));
            } else {
                progress_spinner.finish_with_message(format!("Stored metadata and renamed partial file of {} from {}", file_details.file_name.display(), socket));
            }
        }

        Ok(())
    }

    /// Will attempt to receive data from the next stream in the receive queue and store the data.
    /// 
    /// Will remove the latest item in the receive queue regardless of whether the processing is successful
    /// or not.
    /// 
    /// Will return an false if unsuccessful and true if there is nothing in the queue or the next item
    /// is processed successfully
    pub fn process_next_in_queue(&mut self) -> bool {
        // Retrieve the next item in the queue if available otherwise just return
        match self.receive_queue.pop() {
            Some((mut stream, socket)) => {
                match self.receive(&mut stream, &socket) {
                    Ok(_) => {
                        println!("Successfully received file data from {}", socket);
                        return true;
                    },
                    Err(err) => {
                        println!("Error receiving file data from {}: {}", socket, err);
                        return false;
                    }
                }
            }
            None => {
                return true;
            }
        }
    }
}
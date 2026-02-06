use std::{fs::{self, OpenOptions}, io::{self, BufReader, Read}, net::{IpAddr, SocketAddr, TcpStream}, path::{Path, PathBuf}, thread::{self, sleep}, time::{Duration, SystemTime}};

use indicatif::{ProgressBar, ProgressStyle};
use rusty_monitor::{FileDetails, PemRustLsOrIoError, StreamWrapper, get_client_config};

/// A file to be monitored
#[derive(Debug)]
pub struct MonitoredFile {
    path_buf: PathBuf,
    last_edited: Option<SystemTime>,
}

impl MonitoredFile {
    /// Creates a new instance of `MonitoredFile` with the provided `path_buf`.
    pub fn new(path_buf: PathBuf) -> Self {
        Self {
            path_buf: path_buf,
            last_edited: None,
        }
    }

    /// Checks if `date` is greater than `last_edited`.
    ///
    /// Returns `true` if `last_edited` is `None`.
    pub fn check_needs_update(&self, date: SystemTime) -> bool {
        match self.last_edited {
            Some(time) => date > time,
            None => true,
        }
    }

    /// Updates a the `MonitoredFile` `last_edited` field.
    ///
    /// Will return an false if the `date` provided is earlier than the current `last_edited` and `true` if the update was successful.
    pub fn update_last_edited(&mut self, date: SystemTime) -> bool {
        if !self.check_needs_update(date) {
            return false;
        }
        self.last_edited = Some(date);
        return true;
    }
}

/// Configuration of the `Forwarder`.
#[derive(Debug)]
pub struct ForwarderConfig {
    pub ip: IpAddr,
    pub port: u16,
    pub meta_only: bool,                                            // Whether to send only the metadata or not
    pub file_change_checker_ms: u64,                                // Upon identifying a change in a file, how long will the monitor wait between file size checks to ensure the file has been completely written to
    pub file_change_checker_limit: u64,                             // Upon identifying a change in a file, how many times will the monitor keep checking that the same file has been updated before giving up and moving onto the next file if it continues to be updated
    pub sending_buffer_size_bytes: usize,                           // How many bytes of the file will be loaded into memory and sent at a time
    pub sending_delay_ms: Option<u64>,                              // How much of a delay (in milliseconds) between reading and sending the next buffer size
    pub certificate: Option<PathBuf>,                               // For TLS encryption if a certificate is provided
    pub client_certificate_config: Option<rustls::ClientConfig>,    // Created from a certificate path
    pub monitoring_list: Vec<MonitoredFile>,
}

pub struct Forwarder {
    forwarder_config: ForwarderConfig,
    send_queue: Vec<PathBuf>,
}

impl Forwarder {
    /// Return an instance of `Forwarder` using `forwarder_config`.
    /// 
    /// Will return a rustls, rustls PEM or IO error if it fails to read and process the certificate.
    pub fn form(forwarder_config: ForwarderConfig) -> Result<Self, PemRustLsOrIoError> {
        let mut forwarder = Forwarder { forwarder_config, send_queue: Vec::new() };

        // Handle the configuration for TLS encryption if a certificate was provided
        if let Some(ref path_to_certificate) = forwarder.forwarder_config.certificate {
            forwarder.forwarder_config.client_certificate_config = Some(get_client_config(&path_to_certificate)?);
        }

        return Ok(forwarder);
    }

    /// Goes through the list of monitored files and fills the send queue.
    /// with files that need to be read and sent.
    pub fn fill_send_queue(&mut self) {
        'file_checking: for monitored_file in &mut self.forwarder_config.monitoring_list {
            let path_buf = &monitored_file.path_buf;

            // Check that the file path exists
            if !path_buf.exists() {
                eprintln!("Error: Could not find file at path {}", path_buf.display());
                continue 'file_checking;
            }

            // Check that the file has been updated
            let (file_last_modified_time, metadata) = match fs::metadata(path_buf) {
                Ok(metadata) =>
                    (match metadata.modified() {
                        Ok(modified_time) => modified_time,
                        Err(err) => {
                            eprintln!("Error reading file modified time for {}: {}", path_buf.display(), err);
                            continue 'file_checking;
                        }
                    },
                    metadata),
                Err(err) => {
                    eprintln!("Error reading metadata for {}: {}", path_buf.display(), err);
                    continue 'file_checking;
                }
            };

            // Check that the file needs to be sent
            if monitored_file.check_needs_update(file_last_modified_time) {
                // Check that the file is not currently being written to (otherwise you can end up reading empty or incomplete files)
                let mut last_size = metadata.len();
                let mut same_size = false;

                'change_checking: for _ in 0..self.forwarder_config.file_change_checker_limit {
                    thread::sleep(Duration::from_millis(self.forwarder_config.file_change_checker_ms));
                    match fs::metadata(path_buf) {
                        Ok(metadata) => {
                            same_size = metadata.len() == last_size;
                            last_size = metadata.len();
                        },
                        Err(err) => {
                            eprintln!("Error reading metadata (during change checking) for {}: {}", path_buf.display(), err);
                            continue 'file_checking;
                        }
                    }
                    if same_size {
                        break 'change_checking;
                    }
                }

                if same_size {
                    // If the file path is not already in the send queue, add it to avoid sending the same file multiple times
                    if !self.send_queue.contains(path_buf) {
                        self.send_queue.push(path_buf.clone());
                    }

                    // Update the file last modified time to avoid attempting to send it again before the file is updated
                    monitored_file.update_last_edited(file_last_modified_time);
                } else {
                    eprintln!("Error timed out waiting {}ms for the following the following file at path {} to stop changing", self.forwarder_config.file_change_checker_ms * self.forwarder_config.file_change_checker_limit, path_buf.display());
                    continue 'file_checking;
                }
            }
        }
    }

    /// Returns file details from the provided `path`.
    /// 
    /// Will return an error if unnsuccesful.
    fn get_file_details(&self, path: &Path) -> io::Result<FileDetails> {
        let metadata = fs::metadata(path)?;
        Ok(FileDetails {
            hostname: gethostname::gethostname().to_string_lossy().to_string(),
            file_path: path.to_path_buf(),
            file_name: if let Some(file_name) = path.file_name() { PathBuf::from(file_name) } else { PathBuf::from("Unknown_File_Name") },
            file_size: metadata.len(),
            file_created_time: metadata.created()?,
            file_last_modified_time: metadata.modified()?,
            file_last_accessed_time: metadata.accessed()?,
            meta_only: self.forwarder_config.meta_only,
        })
    }

    /// Will attempt to send the file data, returning an error if unsuccessful.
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
    fn send(&self, path: &Path, socket: SocketAddr) -> Result<(), PemRustLsOrIoError> {
        // Establish a TCP connection to send everything
        let mut tcp_stream = TcpStream::connect(socket)?;
        let mut stream: StreamWrapper;
        let mut connection: rustls::ClientConnection;

        // Establish TLS encryption if a certificate was provided
        if let Some(client_certificate_config) = &self.forwarder_config.client_certificate_config {
            let server_name = rustls::pki_types::ServerName::IpAddress(self.forwarder_config.ip.into());
            connection = rustls::ClientConnection::new(std::sync::Arc::new(client_certificate_config.to_owned()), server_name)?;
            let tls_stream = rustls::Stream::new(&mut connection, &mut tcp_stream);
            stream = StreamWrapper::ClientRustlsStream(tls_stream);
        } else {
            stream = StreamWrapper::TcpStream(tcp_stream);
        }

        // The spinner is intended to provide user feedback
        let progress_spinner = ProgressBar::new_spinner()
            .with_message(format!("Reading and sending metadata of {} to {}", path.display(), socket))
            .with_style(
                ProgressStyle::with_template("[{elapsed_precise}] {msg}").unwrap_or(ProgressStyle::default_spinner())
            );
        progress_spinner.enable_steady_tick(Duration::from_millis(100));

        // Begin by reading the file file details and seralising it to be sent over the stream
        let file_details = self.get_file_details(path)?;
        let mut serialized_file_details = serde_json::to_string(&file_details)?;
        serialized_file_details.push('\n');     // Without adding this new line the sent data does not match the format expected
        stream.write_all(serialized_file_details.as_bytes())?;

        // Finish the spinner to provide user feedback
        progress_spinner.finish_with_message(format!("Sent metadata of {} to {}", path.display(), socket));

        // Only send the file data if the mode is not meta only
        if !file_details.meta_only {
            // Create a progress bar to provide user feedback
            let progress_bar = ProgressBar::new(file_details.file_size)
                .with_message(format!("Reading and sending {} to {}", file_details.file_path.display(), socket))
                .with_style(
                    ProgressStyle::with_template("[{elapsed_precise}] [{bar:50}] {pos}/{len} bytes sent: {msg}").unwrap_or(ProgressStyle::default_bar())
                        .progress_chars("##-")
                );

            // Begin sending the file data one buffer at a time
            let file = OpenOptions::new()
                .read(true)
                .open(path)?;
            let mut reader = BufReader::new(file);
            let mut buffer = vec![0_u8; self.forwarder_config.sending_buffer_size_bytes];
            let mut bytes_sent = 0;
            while bytes_sent < file_details.file_size {
                let bytes_read = reader.read(&mut buffer)?;
                bytes_sent += bytes_read as u64;

                // Handle unexpected end of file
                if bytes_read == 0 {
                    eprintln!("Warning: unexpected end of file when reading and sending: {}", path.display());
                    break;
                }
                stream.write_all(&mut buffer[..bytes_read])?;   // Avoids writing null values

                // Increment progress bar to provide user feedback
                progress_bar.inc(bytes_read.try_into().unwrap_or(0));

                // Pause by delay specified
                if self.forwarder_config.sending_delay_ms.is_some() {
                    sleep(Duration::from_millis(self.forwarder_config.sending_delay_ms.unwrap_or(0)));
                }
            }
            progress_bar.finish_with_message(format!("Sent file data from file at {} to {}", file_details.file_name.display(), socket));
        }

        stream.flush()?;    // Ensure all data is sent from the buffer
        Ok(())
    }

    /// Will attempt to get the file path in the send queue to be read and sent to the provided
    /// IP address and port.
    /// 
    /// Will move the latest item in the send queue to the end of the send queue regardless of whether
    /// the processing is successful or not to ensure that the program does not get stuck on the same
    /// file.
    /// 
    /// Will return an false if unsuccessful and true if there is nothing in the queue or the next item
    /// is processed successfully.
    pub fn process_next_in_queue(&mut self) -> bool {
        // Retrieve the next item in the queue if available otherwise just return
        let path_buf = if let Some(path) = self.send_queue.pop() { path } else { return true; };

        // Create a socket and attempt to send
        let socket = SocketAddr::new(self.forwarder_config.ip, self.forwarder_config.port);
        match self.send(&path_buf, socket) {
            Ok(_) => {
                println!("Successfully sent file data from path {} to IP {} on port {}", path_buf.display(), self.forwarder_config.ip, self.forwarder_config.port);
                return true;
            },
            Err(err) => {
                self.send_queue.push(path_buf.clone());
                eprintln!("Error sending file data at {} to IP {} on port {}: {}", path_buf.display(), self.forwarder_config.ip, self.forwarder_config.port, err);
                return false;
            }
        }
    }
}
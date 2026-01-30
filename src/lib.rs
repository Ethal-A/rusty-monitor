use rcgen::{CertifiedKey};
use rustls::{ClientConfig, RootCertStore, ServerConfig, pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject}};
use serde::{Deserialize, Serialize};
use std::{
    fmt::Display, fs::{self, OpenOptions}, io::{self, BufReader, BufWriter, Read, Write}, net::{IpAddr, TcpStream}, path::PathBuf, time::SystemTime
};

/// File data to be sent to the receiver.
#[derive(Serialize, Deserialize, Debug)]
pub struct FileData {
    pub file_path: PathBuf,
    pub data: Vec<u8>,
    pub accessed: SystemTime,
    pub modified: SystemTime,
}

/// This struct represents metadata and other information (such as whether only the metadata was sent)
/// about the file that is being sent and stored.
#[derive(Serialize, Deserialize, Debug)]
pub struct FileDetails {
    pub hostname: String,
    pub file_path: PathBuf,
    pub file_name: PathBuf,
    pub file_size: u64,
    pub file_created_time: SystemTime,
    pub file_last_modified_time: SystemTime,
    pub file_last_accessed_time: SystemTime,
    pub meta_only: bool,                        // It is important to include this to let the listener know if it should expect file data
}

/// Configuration for the program.
#[derive(Serialize, Deserialize)]
pub struct  RustyMonitorConfig {
    pub ip: IpAddr,
    pub port: u16,
    pub storage: PathBuf,
    pub meta_only: bool,
    pub monitor: Vec<PathBuf>,
    pub file_change_checker_ms: u64,
    pub file_change_checker_limit: u64,
    pub buffer_size_bytes: usize,
    pub sending_delay_ms: Option<u64>,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
}

/// Modifications of the configuration for the program.
#[derive(Debug)]
pub struct RustyMonitorConfigModification {
    pub ip: Option<IpAddr>,
    pub port: Option<u16>,
    pub storage: Option<PathBuf>,
    pub meta_only: Option<bool>,
    pub add_monitoring: Option<Vec<PathBuf>>,
    pub remove_monitoring: Option<Vec<PathBuf>>,
    pub file_change_checker_ms: Option<u64>,
    pub file_change_checker_limit: Option<u64>,
    pub buffer_size_bytes: Option<usize>,
    pub sending_delay_ms: Option<u64>,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
}

/// Generates a monitoring configuration file at `path_to_config` with the content `config`.
pub fn create_config(config: &RustyMonitorConfig, path_to_config: &PathBuf) -> io::Result<()> {
    let file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(path_to_config)?;
    let buf_writer = BufWriter::new(file);
    serde_json::to_writer(buf_writer, config)?;
    return Ok(());
}

/// Modifies the provided `config` with the contents inside `modification`.
/// 
/// Returns a new `RustyMonitorConfig` with the changes to `config` specified in `modification`.
pub fn modify_config(config: &RustyMonitorConfig, modification: &RustyMonitorConfigModification) -> RustyMonitorConfig {
    let mut modified_config = RustyMonitorConfig {
        ip: modification.ip.unwrap_or(config.ip),
        port: modification.port.unwrap_or(config.port),
        meta_only: modification.meta_only.unwrap_or(config.meta_only),
        storage: modification.storage.as_ref().unwrap_or(&PathBuf::from(config.storage.clone())).to_path_buf(),
        monitor: Vec::new(),
        file_change_checker_ms: modification.file_change_checker_ms.unwrap_or(config.file_change_checker_ms),
        file_change_checker_limit: modification.file_change_checker_limit.unwrap_or(config.file_change_checker_limit),
        buffer_size_bytes: modification.buffer_size_bytes.unwrap_or(config.buffer_size_bytes),
        sending_delay_ms: modification.sending_delay_ms,
        certificate: None,  // Handled in match statement later
        key: None,          // Handled in match statement later
    };
    
    // Replace option if something was provided and keep the same otherwise
    match &modification.certificate {
        Some(certificate) => { modified_config.certificate = Some(certificate.clone()) },
        None => { modified_config.certificate = config.certificate.clone() }
    }
    match &modification.key {
        Some(key) => { modified_config.key = Some(key.clone()) },
        None => { modified_config.key = config.key.clone() }
    }

    // To modify the vector of monitoring paths, a clone is created.
    let mut new_monitoring = config.monitor.clone();

    // Atempt to add paths to be monitored
    match &modification.add_monitoring {
        Some(path_buf_list) => {
            for path_buf in path_buf_list {
                // Check that it does not already exist
                let idx = new_monitoring.iter().position(|x| *x == *path_buf);
                if let Some(_) = idx {
                    eprintln!("Path to add provided already exists in the existing monitoring configuration: {}", path_buf.display());
                } else {
                    new_monitoring.push(PathBuf::from(path_buf));
                }
            }
        },
        _ => ()
    }

    // Attempt to remove a path and gracefully provide an error message if failure occurs.
    match &modification.remove_monitoring {
        Some(path_buf_list) => {
            for path_buf in path_buf_list {
                // Check that it exists
                let idx = new_monitoring.iter().position(|x| *x == *path_buf);
                if let Some(idx) = idx {
                    new_monitoring.remove(idx);
                } else {
                    eprintln!("Path to remove provided does not exist in the existing monitoring configuration: {}", path_buf.display());
                }
            }
        },
        _ => ()
    }

    modified_config.monitor = new_monitoring;
    return modified_config;
}

/// Reads and deserializes the monitoring configuration file at `path_to_config`.
pub fn get_config(path_to_config: &PathBuf) -> io::Result<RustyMonitorConfig> {
    // Open the file and attempt to read from it
    let file = fs::OpenOptions::new()
            .read(true)
            .open(path_to_config)?;
    
    let mut content = Vec::new();
    BufReader::new(file).read_to_end(&mut content)?;

    // Deserialize the content
    let config = serde_json::from_slice::<RustyMonitorConfig>(&content)?;
    return Ok(config);
}

/// Represents either a certificate generation error or an IO error
#[derive(Debug)]
pub enum CertOrIoError {
    CertError(rcgen::Error),
    IoError(io::Error),
}

/// Generates a self-signed certificate for TLS encryption.
/// 
/// Will return an error which is either a certificate error or IO error if unsuccessful.
pub fn generate_self_signed_certificate(path_to_certificate: &PathBuf, path_to_signing_key: &PathBuf, subject_alt_names: Vec<String>) -> Result<(), CertOrIoError> {
    // Generate the certificate and signing key
    match rcgen::generate_simple_self_signed(subject_alt_names) {
        Ok(CertifiedKey { cert, signing_key }) => {
            // Store certificate
            match fs::write(path_to_certificate, cert.pem()) {
                Ok(_) => (),
                Err(err) => {
                    return Err(CertOrIoError::IoError(err));
                }
            }

            // Store signing key
            match fs::write(path_to_signing_key, signing_key.serialize_pem()) {
                Ok(_) => (),
                Err(err) => {
                    return Err(CertOrIoError::IoError(err));
                }
            }
        },
        Err(err) => {
            // Return certificate error
            return Err(CertOrIoError::CertError(err));
        }
    }
    
    return Ok(());
}


/// Allows handling of rustls PEM errors, rustls or IO errors
#[derive(Debug)]
pub enum PemRustLsOrIoError {
    PemError(rustls::pki_types::pem::Error),
    RustlsError(rustls::Error),
    IoError(io::Error),
}

impl Display for PemRustLsOrIoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PemRustLsOrIoError::IoError(err) => err.fmt(f),
            PemRustLsOrIoError::PemError(err) => err.fmt(f),
            PemRustLsOrIoError::RustlsError(err) => err.fmt(f),
        }
    }
}

impl From<io::Error> for PemRustLsOrIoError {
    fn from(err: io::Error) -> Self {
        PemRustLsOrIoError::IoError(err)
    }
}

impl From<rustls::Error> for PemRustLsOrIoError {
    fn from(err: rustls::Error) -> Self {
        PemRustLsOrIoError::RustlsError(err)
    }
}

impl From<rustls::pki_types::pem::Error> for PemRustLsOrIoError {
    fn from(err: rustls::pki_types::pem::Error) -> Self {
        PemRustLsOrIoError::PemError(err)
    }
}

impl From<serde_json::Error> for PemRustLsOrIoError {
    fn from(err: serde_json::Error) -> Self {
        PemRustLsOrIoError::IoError(io::Error::from(err))
    }
}

/// Allows handling of both TCP stream and rustls stream
#[derive(Debug)]
pub enum StreamWrapper<'a> {
    TcpStream(TcpStream),
    ClientRustlsStream(rustls::Stream<'a, rustls::ClientConnection, TcpStream>),
    ServerRustlsStream(rustls::StreamOwned<rustls::ServerConnection, TcpStream>),
}

impl StreamWrapper<'_> {
    pub fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        match self {
            StreamWrapper::TcpStream(tcp_stream) => return tcp_stream.write_all(buf),
            StreamWrapper::ClientRustlsStream(rustls_stream) => return rustls_stream.write_all(buf),
            StreamWrapper::ServerRustlsStream(rustls_stream) => return rustls_stream.write_all(buf),
        }
    }

    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            StreamWrapper::TcpStream(tcp_stream) => return tcp_stream.read(buf),
            StreamWrapper::ClientRustlsStream(rustls_stream) => return rustls_stream.read(buf),
            StreamWrapper::ServerRustlsStream(rustls_stream) => return rustls_stream.read(buf),
        }
    }

    pub fn flush(&mut self) -> io::Result<()> {
        match self {
            StreamWrapper::TcpStream(tcp_stream) => return tcp_stream.flush(),
            StreamWrapper::ClientRustlsStream(rustls_stream) => return rustls_stream.flush(),
            StreamWrapper::ServerRustlsStream(rustls_stream) => return rustls_stream.flush(),
        }
    }
}

impl Read for StreamWrapper<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            StreamWrapper::TcpStream(tcp_stream) => return tcp_stream.read(buf),
            StreamWrapper::ClientRustlsStream(rustls_stream) => return rustls_stream.read(buf),
            StreamWrapper::ServerRustlsStream(rustls_stream) => return rustls_stream.read(buf),
        }
    }
}

/// Reads the certificate at `path_to_certificate` and returns a client config.
/// 
/// Note that it is assumed that the certificate is self-signed.
/// 
/// Will return a rustls, rustls PEM or IO error if it fails to read and process the certificate.
pub fn get_client_config(path_to_certificate: &PathBuf) -> Result<ClientConfig, PemRustLsOrIoError> {
    // Read certificate from file
    let file = OpenOptions::new()
        .read(true)
        .open(path_to_certificate).map_err(|err| PemRustLsOrIoError::IoError(err))?;
    let cert_dir = CertificateDer::from_pem_reader(file).map_err(|err| PemRustLsOrIoError::PemError(err))?;

    // Create root certificate of just the self signed certificate provided
    let mut root_cert = RootCertStore::empty();
    root_cert.add(cert_dir).map_err(|err| PemRustLsOrIoError::RustlsError(err))?;

    // Create client config for certification
    let client_config = rustls::ClientConfig::builder()
        .with_root_certificates(root_cert)
        .with_no_client_auth();

    return Ok(client_config);
}

/// Reads the certificate at `path_to_certificate` and the private key at `path_to_private_key` and returns a server config.
/// 
/// Note that it is assumed that the certificate is self-signed and that there is no client authentication.
/// 
/// Will return a rustls, rustls PEM or IO error if it fails to read and process the certificate.
pub fn get_server_config(path_to_certificate: &PathBuf, path_to_private_key: &PathBuf) -> Result<ServerConfig, PemRustLsOrIoError> {
    // Read the certificate from the file
    let cert_file = OpenOptions::new()
        .read(true)
        .open(path_to_certificate).map_err(|err| PemRustLsOrIoError::IoError(err))?;
    let cert_dir = CertificateDer::from_pem_reader(cert_file).map_err(|err| PemRustLsOrIoError::PemError(err))?;

    // Read the private key from the file
    let priv_file = OpenOptions::new()
        .read(true)
        .open(path_to_private_key).map_err(|err| PemRustLsOrIoError::IoError(err))?;
    let priv_key = PrivateKeyDer::from_pem_reader(priv_file).map_err(|err| PemRustLsOrIoError::PemError(err))?;

    // Create server config
    let server_config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_dir], priv_key)?;

    return Ok(server_config);
}
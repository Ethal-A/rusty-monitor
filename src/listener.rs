use std::{
    fs::{self, OpenOptions}, io::{self, BufWriter, Read, Write}, net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener}, path::PathBuf
};

use chrono::{DateTime, Utc};
use rusty_monitor::FileData;

#[derive(serde::Serialize)]
struct MetdataRow<'a> {
    #[serde(rename = "Original Location")]
    original_location: &'a PathBuf,
    #[serde(rename = "Access Time")]
    accessed_time: String,
    #[serde(rename = "Modified Time")]
    modified_time: String,
}

const METADATA_FILE_NAME: &str = "metadata.csv";

pub struct ListenConfig {
    pub port: u16,
    pub storage: PathBuf,
}

/// Takes a `listen_config` and will listen on the port specified and storage data at the storage specified
pub fn listen(listen_config: ListenConfig) -> io::Result<()> {
    let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0,0,0,0)), listen_config.port);
    let dir = &listen_config.storage;
    // Create the directory if it does not already exist
    if !dir.exists() {
        fs::create_dir_all(dir)?;
    }

    // Listen for incoming data
    let tcp_listener = TcpListener::bind(socket)?;
    for stream in tcp_listener.incoming() {
        let mut stream = stream?;
        println!("Data being received from {}", stream.local_addr()?);
        
        // Receive and deseralize the incoming data
        let mut buffer = Vec::new();
        stream.read_to_end(&mut buffer)?;
        let file_data = serde_json::from_slice::<FileData>(&buffer)?;

        // Retrieve metadata
        let accessed_date_time: DateTime<Utc> = file_data.accessed.into();
        let modified_date_time: DateTime<Utc> = file_data.modified.into();
        let metadata_row = MetdataRow {
            original_location: &file_data.file_path,
            accessed_time: format!("{}", accessed_date_time.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
            modified_time: format!("{}", modified_date_time.format("%Y-%m-%dT%H:%M:%S%.3fZ"))
        };

        // Open the metdata file to write to it
        let mut metdata_file_path = PathBuf::from(dir);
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

        // Write metadata
        let mut metadata_wtr = csv::WriterBuilder::new()
            .has_headers(does_not_exist_or_is_empty)
            .from_writer(metadata_file);
        metadata_wtr.serialize(metadata_row)?;
        metadata_wtr.flush()?;

        // Check if the file content was transferred and if nothing was, a local copy will not be stored - could be because the forwarder is configured to send metadata only
        if file_data.data.len() > 0 {
            // Store the transferred file
            if let Some(original_file_name) = file_data.file_path.file_name() {
                // Create path to file locally to be stored
                let mut file_path = dir.to_owned();
                file_path.push(original_file_name);
                let file = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(file_path)?;
    
                // Write data to the file
                let mut file_wtr = BufWriter::new(file);
                file_wtr.write_all(&file_data.data)?;
            } else {
                println!("Original file name was 'none' and could not be stored")
            }
        }

        println!("{:?}", file_data);
    }

    return Ok(());
}
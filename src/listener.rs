use std::{
    io::{self, Read},
    net::{SocketAddr, TcpListener}, path::PathBuf,
};

use chrono::{DateTime, Utc};
use rusty_monitor::FileData;

/// Listens on `socket` for `FileData` and stores the details inside `path_buf`.
pub fn listen(socket: SocketAddr, path_buf: &PathBuf) -> io::Result<()> {
    // Receive incoming data
    let tcp_listener = TcpListener::bind(socket)?;
    for stream in tcp_listener.incoming() {
        let mut stream = stream?;
        println!("Data being received from {}", stream.local_addr()?);

        let mut buffer = Vec::new();
        stream.read_to_end(&mut buffer)?;
        let file_data = serde_json::from_slice::<FileData>(&buffer)?;

        // Store the metadata inside the path
        let mut wtr = csv::Writer::from_writer(io::stdout()); // TODO: create a new file if it does not exist
        wtr.write_record(["Original File Path", "Date Accessed", "Date Modified"])?; // TODO: check if header already exists
        let accessed_date_time: DateTime<Utc> = file_data.accessed.into();
        let modified_date_time: DateTime<Utc> = file_data.modified.into();
        wtr.serialize((
            &file_data.file_path,
            format!("{}", accessed_date_time.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
            format!("{}", modified_date_time.format("%Y-%m-%dT%H:%M:%S%.3fZ"))
        ))?; //TODO: write to a record

        println!("{:?}", file_data);
    }

    return Ok(());
}

// Alternative:
    // // Receive incoming connection
    // let tcp_listener = TcpListener::bind(socket)?;
    // let (stream, addr) = TcpListener::accept(&tcp_listener)?;
    // println!("Receiving incoming connection from {}", addr);

    // // Deserialize the incoming data
    // let buf_reader = BufReader::new(stream);
    // let serialized_data = buf_reader.read_to_end();
use std::{
    io::{self, Read},
    net::{SocketAddr, TcpListener}, path::PathBuf,
};

use rusty_monitor::FileData;

/// Listens on `socket` for `FileData` and stores the details inside `path_buf`.
pub fn listen(socket: SocketAddr, path_buf: &PathBuf) -> io::Result<()> {
    let tcp_listener = TcpListener::bind(socket)?;
    for stream in tcp_listener.incoming() {
        let mut buffer = String::new();
        stream?.read_to_string(&mut buffer)?;
        let file_data = serde_json::from_str::<FileData>(&buffer);

        // TODO: Store the file data
        println!("{:?}", file_data);
    }

    return Ok(());
}
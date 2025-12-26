use std::{
    io::{self, Read},
    net::{TcpListener, ToSocketAddrs},
};

use rusty_monitor::FileData;

pub struct Listener<A: ToSocketAddrs> {
    address: A,
}

impl<A: ToSocketAddrs> Listener<A> {
    pub fn new(address: A) -> Self {
        Self { address: address }
    }

    /// Listens on the address `address` provided when `Listener` is created
    /// for incoming `FileData`.
    ///
    /// TODO: Stores FileData at <todo>
    pub fn listen(&self) -> io::Result<()> {
        let tcp_listener = TcpListener::bind(&self.address)?;
        for stream in tcp_listener.incoming() {
            let mut buffer = String::new();
            stream?.read_to_string(&mut buffer)?;
            let file_data = serde_json::from_str::<FileData>(&buffer);

            // TODO: Store the file data
            println!("{:?}", file_data);
        }

        return Ok(());
    }
}

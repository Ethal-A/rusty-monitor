use serde::{Deserialize, Serialize};
use std::{
    fs::{self, Metadata},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

/// A file to be monitored
pub struct TargetFile {
    path_buf: PathBuf,
    last_edited: Option<SystemTime>,
}

impl TargetFile {
    pub fn new(path_buf: PathBuf) -> Self {
        Self {
            path_buf: path_buf,
            last_edited: None,
        }
    }

    /// Checks if `date` is greater than `last_edited`
    ///
    /// Returns `true` if `last_edited` is `None`
    pub fn check_needs_update(&self, date: SystemTime) -> bool {
        self.last_edited == None || (date > self.last_edited.unwrap())
    }

    /// Updates a the `TargetFile` `last_edited` field
    ///
    /// Will return an false if the `date` provided is earlier than the current `last_edited` and `true` if the update was successful
    pub fn update_last_edited(&mut self, date: SystemTime) -> bool {
        if !self.check_needs_update(date) {
            return false;
        }
        self.last_edited = Some(date);
        return true;
    }
}

/// File data to be sent to the receiver
#[derive(Serialize, Deserialize, Debug)]
pub struct FileData {
    file_path: PathBuf,
    data: Vec<u8>,
    accessed: SystemTime,
    modified: SystemTime,
}

pub struct Forwarder {
    to_monitor: Vec<TargetFile>,
    send_queue: Vec<FileData>,
}

impl Forwarder {
    pub fn new() -> Self {
        Self {
            to_monitor: Vec::new(),
            send_queue: Vec::new(),
        }
    }

    /// Adds `target_file` to `to_monitor` in the `Forwarder` struct
    ///
    /// The list of target files in `to_monitor` will be monitored
    pub fn add_monitoring_of(&mut self, target_file: TargetFile) -> io::Result<()> {
        // Check that the file path is valid and that it is a file (not a directory)
        let path = target_file.path_buf.as_path();
        let metadata = fs::metadata(path)?; // Any errors can be raised
        if !metadata.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Path provided is not to a file: {:?}", path),
            ));
        }

        self.to_monitor.push(target_file);
        Ok(())
    }

    /// Returns the last `modified` and `accessed` times for a provided file `path`.
    fn get_modified_and_accessed(path: &Path) -> std::io::Result<(Metadata, SystemTime, SystemTime)> {
        let metadata = fs::metadata(path)?;
        let modified = metadata.modified()?;
        let accessed = metadata.accessed()?;
        Ok((metadata, modified, accessed))
    }

    /// Checks if the file size `last_size` has changed since the size of `path`
    /// was last checked and returns true if the file size is the same and false
    /// if it has changed. Will also return the most recently read file size.
    ///
    /// Helps avoid the problem of the file being read while it is being changed
    ///
    /// Note that if the file is updated without the size of the file changing,
    /// this approach will fail to recognise that the file was has not stopped
    /// updating. To solve this the function would need to check hashes but that
    /// is very intensive.
    fn has_changed(path: &Path, last_size: u64) -> std::io::Result<(bool, u64)> {
        let cur_size = fs::metadata(path)?.len();
        if cur_size == last_size {
            return Ok((true, cur_size));
        } else {
            return Ok((false, cur_size));
        }
    }

    /// Goes through list of target files `to_monitor` and fills
    /// `send_queue` with `FileData` if the `TargetFile` has been updated since this was last called
    pub fn fill_send_queue(&mut self) {
        'file_reading: for target_file in &mut self.to_monitor {
            // Check if the file has been updated
            let path = target_file.path_buf.as_path();
            let (metadata, modified, accessed) = match Forwarder::get_modified_and_accessed(path) {
                Ok((metadata, modified, accessed)) => (metadata, modified, accessed),
                Err(err) => {
                    eprintln!("Error reading metadata for {:?}: {}", path, err);
                    continue;
                }
            };

            if target_file.check_needs_update(modified) {
                // Check that the file is not currently being written to (otherwise you can end up reading empty or incomplete files)
                let mut last_size = metadata.len();
                let mut same = false;
                let upper_range = 3 * 10 ^ 3; // Will at most wait just under 30 seconds
                for _ in 0..upper_range {
                    thread::sleep(Duration::from_millis(10));
                    (same, last_size) = match Forwarder::has_changed(path, last_size) {
                        Ok((same, cur_size)) => (same, cur_size),
                        Err(err) => {
                            eprintln!("Error reading metadata for {:?}: {}", path, err);
                            continue 'file_reading;
                        }
                    };
                    if same {
                        break;
                    }
                }

                if same {
                    let data = match fs::read(path) {
                        Ok(data) => data,
                        Err(err) => {
                            eprintln!("Error reading data for {:?}: {}", path, err);
                            continue 'file_reading;
                        }
                    };

                    self.send_queue.push(FileData {
                        file_path: path.to_path_buf(),
                        data: data,
                        accessed: accessed,
                        modified: modified,
                    });
                    target_file.update_last_edited(modified);
                } else {
                    eprintln!("Timed out waiting for file to stop changing: {:?}", path);
                    continue 'file_reading;
                }
            }
        }
    }

    /// Sends the `FileData` at the top of the send queue to the provided `target_address`
    /// Will not remove the data from the top of the send queue if the sending fails.
    pub fn pop_and_send(&mut self, target_address: String) -> std::io::Result<bool> {
        // Check that the send queue is not empty
        let file_data: Option<&FileData> = self.send_queue.get(0);
        if file_data.is_none() {
            return Ok(false);
        }

        // Establish a TCP connection and send the file data
        let mut stream = std::net::TcpStream::connect(target_address)?;
        let file_data_seralised = serde_json::to_string(&file_data)?;
        stream.write_all(file_data_seralised.as_bytes())?;

        // Remove from top of the queue
        self.send_queue.pop();
        return Ok(true);
    }
}

use serde::{Deserialize, Serialize, de::value::Error};
use std::{
    alloc::System,
    fs::{self, Metadata},
    os::windows::fs::MetadataExt,
    path::Path,
    path::PathBuf,
    time::SystemTime,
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
#[derive(Serialize, Deserialize)]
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
    pub fn add_monitoring_of(&mut self, target_file: TargetFile) {
        self.to_monitor.push(target_file);
    }

    /// Returns the last `modified` and `accessed` times for a provided file `path`.
    fn get_modified_and_accessed(path: &Path) -> std::io::Result<(SystemTime, SystemTime)> {
        let metadata = fs::metadata(path)?;
        let modified = metadata.modified()?;
        let accessed = metadata.accessed()?;
        Ok((modified, accessed))
    }

    /// Goes through list of target files `to_monitor` and fills
    /// `send_queue` with `FileData` if the `TargetFile` has been updated since this was last called
    pub fn fill_send_queue(&mut self) {
        for target_file in &mut self.to_monitor {
            // Check if the file has been updated
            let path = &target_file.path_buf;
            let (modified, accessed) = match Forwarder::get_modified_and_accessed(path) {
                Ok((modified, accessed)) => (modified, accessed),
                Err(err) => {
                    eprintln!("Error reading metadata for {}: {}", path.display(), err);
                    continue;
                }
            };

            if target_file.check_needs_update(modified) {
                // Read data and add to queue
                let data = match fs::read(path) {
                    Ok(data) => data,
                    Err(err) => {
                        eprintln!("Error reading data for {}: {}", path.display(), err);
                        continue;
                    }
                };

                self.send_queue.push(FileData {
                    file_path: path.clone(),
                    data: data,
                    accessed: accessed,
                    modified: modified,
                });
                target_file.update_last_edited(modified);
            }
        }
    }

    /// Pops the top item from `send_queue`
    /// 
    /// Returns either `FileData` or `None`
    pub fn pop_send_queue(&mut self) -> Option<FileData> {
        self.send_queue.pop()
    }
}

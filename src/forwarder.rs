use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::SystemTime};

/// A file to be monitored
struct TargetFile {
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
struct FileData {
    file_name: PathBuf,
    data: Vec<u8>,
    accessed: SystemTime,
    modified: SystemTime,
}

pub struct Forwarder {
    to_moitor: Vec<TargetFile>,
    send_queue: Vec<FileData>,
}

// TODO: Forwarder implementations

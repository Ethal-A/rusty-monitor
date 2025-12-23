use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::SystemTime,
};

/// File data to be sent to the receiver
#[derive(Serialize, Deserialize, Debug)]
pub struct FileData {
    pub file_path: PathBuf,
    pub data: Vec<u8>,
    pub accessed: SystemTime,
    pub modified: SystemTime,
}
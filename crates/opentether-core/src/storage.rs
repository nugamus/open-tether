//! PTP StorageInfo dataset parsing (with the Z 6 padding byte quirk).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageInfo {
    pub storage_type: u16,
    pub filesystem_type: u16,
    pub access: u16,
    pub capacity: u64,
    pub free_bytes: u64,
    pub free_images: u32,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objects: Option<u32>,
}

/// Parse a PTP StorageInfo dataset as returned by the Z 6 (padding byte at offset 26,
/// string length at 27, characters at 28).
pub fn parse_storage_info(data: &[u8]) -> Result<StorageInfo, String> {
    if data.len() < 28 {
        return Err("StorageInfo too short".to_string());
    }
    let u16_at = |o: usize| u16::from_le_bytes([data[o], data[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let u64_at = |o: usize| {
        let mut b = [0u8; 8];
        b.copy_from_slice(&data[o..o + 8]);
        u64::from_le_bytes(b)
    };
    let storage_type = u16_at(0);
    let filesystem_type = u16_at(2);
    let access = u16_at(4);
    let capacity = u64_at(6);
    let free_bytes = u64_at(14);
    let free_images = u32_at(22);
    let n = data[27] as usize;
    let mut label = String::new();
    if 28 + n * 2 <= data.len() {
        label = crate::ptpip::decode_utf16le(&data[28..28 + n * 2])
            .trim_end_matches('\0')
            .to_string();
    }
    Ok(StorageInfo {
        storage_type,
        filesystem_type,
        access,
        capacity,
        free_bytes,
        free_images,
        label,
        objects: None,
    })
}

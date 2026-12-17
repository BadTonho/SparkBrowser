//! Binary reply of the Lumen commands: `[u32 LE metadata length][metadata JSON][RGBA8 pixels]`.
//!
//! Raw pixels skip the PNG and base64 work on both sides, and are left out when nothing was redrawn.
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LumenFrameInfo {
    pub url: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// The page shows a hand cursor at the last pointer position.
    pub pointer: bool,
    /// Host time spent on the command, including the network.
    pub elapsed_ms: f64,
}

pub fn encode(info: &LumenFrameInfo, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let meta = serde_json::to_vec(info).map_err(|e| format!("lumen.frame_failed: {e}"))?;
    let length = u32::try_from(meta.len()).map_err(|e| format!("lumen.frame_failed: {e}"))?;
    let mut reply = Vec::with_capacity(4 + meta.len() + pixels.len());
    reply.extend_from_slice(&length.to_le_bytes());
    reply.extend_from_slice(&meta);
    reply.extend_from_slice(pixels);
    Ok(reply)
}

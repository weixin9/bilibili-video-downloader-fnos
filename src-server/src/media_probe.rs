use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaSpecs {
    pub duration_sec: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub bitrate_kbps: Option<u32>,
}

/// 轻量读取 MP4/M4A/MOV 容器的 moov box 提取时长、分辨率、编码、帧率与平均码率
pub fn probe_media_specs(path: &Path, file_size: u64) -> MediaSpecs {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    if !matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "m4a") {
        return MediaSpecs::default();
    }

    let Ok(mut file) = File::open(path) else {
        return MediaSpecs::default();
    };
    let file_len = if file_size > 0 {
        file_size
    } else {
        file.metadata().map(|m| m.len()).unwrap_or(0)
    };
    if file_len < 8 {
        return MediaSpecs::default();
    }

    let Some(moov) = read_moov_box(&mut file, file_len) else {
        return MediaSpecs::default();
    };
    parse_moov(&moov, file_len)
}

fn read_moov_box(file: &mut File, file_len: u64) -> Option<Vec<u8>> {
    const MAX_MOOV_SIZE: u64 = 32 * 1024 * 1024;
    let mut pos: u64 = 0;
    let mut header = [0u8; 8];

    while pos + 8 <= file_len {
        file.seek(SeekFrom::Start(pos)).ok()?;
        file.read_exact(&mut header).ok()?;
        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
        let box_type = [header[4], header[5], header[6], header[7]];

        let (box_size, header_len) = if size32 == 1 {
            if pos + 16 > file_len {
                break;
            }
            let mut ext = [0u8; 8];
            file.read_exact(&mut ext).ok()?;
            (u64::from_be_bytes(ext), 16u64)
        } else if size32 == 0 {
            (file_len - pos, 8u64)
        } else {
            (size32, 8u64)
        };

        if box_size < header_len || pos.saturating_add(box_size) > file_len {
            break;
        }

        if box_type == *b"moov" {
            let payload_len = box_size - header_len;
            if payload_len > MAX_MOOV_SIZE {
                return None;
            }
            let mut buf = vec![0u8; payload_len as usize];
            file.read_exact(&mut buf).ok()?;
            return Some(buf);
        }

        pos = pos.saturating_add(box_size);
    }

    None
}

fn iter_boxes(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let size32 =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];

        let (box_size, header_len) = if size32 == 1 {
            if pos + 16 > data.len() {
                break;
            }
            let ext = u64::from_be_bytes([
                data[pos + 8],
                data[pos + 9],
                data[pos + 10],
                data[pos + 11],
                data[pos + 12],
                data[pos + 13],
                data[pos + 14],
                data[pos + 15],
            ]);
            let Ok(ext_usize) = usize::try_from(ext) else {
                break;
            };
            (ext_usize, 16usize)
        } else if size32 == 0 {
            (data.len() - pos, 8usize)
        } else {
            (size32, 8usize)
        };

        if box_size < header_len || pos.saturating_add(box_size) > data.len() {
            break;
        }

        out.push((box_type, &data[pos + header_len..pos + box_size]));
        pos += box_size;
    }
    out
}

fn read_be_u16(data: &[u8], offset: usize) -> Option<u16> {
    let s = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

fn read_be_u32(data: &[u8], offset: usize) -> Option<u32> {
    let s = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_be_u64(data: &[u8], offset: usize) -> Option<u64> {
    let s = data.get(offset..offset + 8)?;
    Some(u64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn parse_mvhd_duration(payload: &[u8]) -> Option<u64> {
    let version = *payload.first()?;
    let (timescale, duration) = if version == 0 {
        (read_be_u32(payload, 12)?, read_be_u32(payload, 16)? as u64)
    } else if version == 1 {
        (read_be_u32(payload, 20)?, read_be_u64(payload, 24)?)
    } else {
        return None;
    };
    if timescale == 0 || duration == 0 {
        return None;
    }
    Some((duration as f64 / timescale as f64).round() as u64)
}

fn parse_tkhd_dimensions(payload: &[u8]) -> Option<(u32, u32)> {
    let version = *payload.first()?;
    let (w_fixed, h_fixed) = if version == 0 {
        (read_be_u32(payload, 76)?, read_be_u32(payload, 80)?)
    } else if version == 1 {
        (read_be_u32(payload, 88)?, read_be_u32(payload, 92)?)
    } else {
        return None;
    };
    let w = w_fixed >> 16;
    let h = h_fixed >> 16;
    if w > 0 && h > 0 { Some((w, h)) } else { None }
}

fn parse_mdhd_timescale(payload: &[u8]) -> Option<u32> {
    let version = *payload.first()?;
    let ts = if version == 0 {
        read_be_u32(payload, 12)?
    } else if version == 1 {
        read_be_u32(payload, 20)?
    } else {
        return None;
    };
    if ts > 0 { Some(ts) } else { None }
}

fn map_video_codec(fourcc: &[u8]) -> Option<String> {
    let name = match fourcc {
        b"avc1" | b"avc3" => "AVC (H.264)",
        b"hev1" | b"hvc1" => "HEVC (H.265)",
        b"av01" => "AV1",
        b"vp09" => "VP9",
        b"dvh1" | b"dvhe" => "Dolby Vision",
        b"mp4v" => "MPEG-4",
        _ => {
            let s = std::str::from_utf8(fourcc).ok()?.trim();
            if s.is_empty() {
                return None;
            }
            return Some(s.to_uppercase());
        }
    };
    Some(name.to_string())
}

fn map_audio_codec(fourcc: &[u8]) -> Option<String> {
    let name = match fourcc {
        b"mp4a" => "AAC",
        b"fLaC" => "FLAC",
        b"ec-3" => "E-AC-3 (杜比数字+)",
        b"ac-3" => "AC-3 (杜比数字)",
        b"Opus" => "Opus",
        b"alac" => "ALAC",
        _ => {
            let s = std::str::from_utf8(fourcc).ok()?.trim();
            if s.is_empty() {
                return None;
            }
            return Some(s.to_uppercase());
        }
    };
    Some(name.to_string())
}

fn parse_stts_fps(payload: &[u8], timescale: u32) -> Option<f64> {
    let entry_count = read_be_u32(payload, 4)? as usize;
    let max_entries = ((payload.len().saturating_sub(8)) / 8)
        .min(entry_count)
        .min(200_000);
    let mut total_samples: u64 = 0;
    let mut total_delta: u64 = 0;
    for i in 0..max_entries {
        let base = 8 + i * 8;
        let count = read_be_u32(payload, base)? as u64;
        let delta = read_be_u32(payload, base + 4)? as u64;
        total_samples = total_samples.saturating_add(count);
        total_delta = total_delta.saturating_add(count.saturating_mul(delta));
    }
    if total_samples == 0 || total_delta == 0 {
        return None;
    }
    let fps = (timescale as f64) * (total_samples as f64) / (total_delta as f64);
    if fps > 0.0 && fps <= 240.0 {
        Some((fps * 100.0).round() / 100.0)
    } else {
        None
    }
}

fn parse_moov(moov: &[u8], file_size: u64) -> MediaSpecs {
    let mut specs = MediaSpecs::default();

    for (box_type, payload) in iter_boxes(moov) {
        if box_type == *b"mvhd" && specs.duration_sec.is_none() {
            specs.duration_sec = parse_mvhd_duration(payload);
        } else if box_type == *b"trak" {
            let mut tkhd_dims: Option<(u32, u32)> = None;
            let mut mdia_payload: Option<&[u8]> = None;

            for (t_type, t_payload) in iter_boxes(payload) {
                if t_type == *b"tkhd" {
                    tkhd_dims = parse_tkhd_dimensions(t_payload);
                } else if t_type == *b"mdia" {
                    mdia_payload = Some(t_payload);
                }
            }

            let Some(mdia) = mdia_payload else {
                continue;
            };

            let mut handler: Option<[u8; 4]> = None;
            let mut mdhd_timescale: Option<u32> = None;
            let mut minf_payload: Option<&[u8]> = None;

            for (m_type, m_payload) in iter_boxes(mdia) {
                if m_type == *b"hdlr" && m_payload.len() >= 12 {
                    handler = Some([m_payload[8], m_payload[9], m_payload[10], m_payload[11]]);
                } else if m_type == *b"mdhd" {
                    mdhd_timescale = parse_mdhd_timescale(m_payload);
                } else if m_type == *b"minf" {
                    minf_payload = Some(m_payload);
                }
            }

            let Some(handler) = handler else {
                continue;
            };
            let Some(minf) = minf_payload else {
                continue;
            };

            let stbl = iter_boxes(minf)
                .into_iter()
                .find(|(b, _)| *b == *b"stbl")
                .map(|(_, p)| p);
            let Some(stbl) = stbl else {
                continue;
            };

            for (s_type, s_payload) in iter_boxes(stbl) {
                if s_type == *b"stsd" && s_payload.len() >= 16 {
                    let fourcc = &s_payload[12..16];
                    if handler == *b"vide" {
                        if specs.video_codec.is_none() {
                            specs.video_codec = map_video_codec(fourcc);
                        }
                        if specs.width.is_none() || specs.height.is_none() {
                            let stsd_dims = read_be_u16(s_payload, 40)
                                .zip(read_be_u16(s_payload, 42))
                                .filter(|(w, h)| *w > 0 && *h > 0)
                                .map(|(w, h)| (w as u32, h as u32));
                            if let Some((w, h)) = stsd_dims.or(tkhd_dims) {
                                specs.width = Some(w);
                                specs.height = Some(h);
                            }
                        }
                    } else if handler == *b"soun" && specs.audio_codec.is_none() {
                        specs.audio_codec = map_audio_codec(fourcc);
                    }
                } else if s_type == *b"stts"
                    && handler == *b"vide"
                    && specs.fps.is_none()
                    && let Some(ts) = mdhd_timescale
                {
                    specs.fps = parse_stts_fps(s_payload, ts);
                }
            }

            if handler == *b"vide"
                && (specs.width.is_none() || specs.height.is_none())
                && let Some((w, h)) = tkhd_dims
            {
                specs.width = Some(w);
                specs.height = Some(h);
            }
        }
    }

    if let Some(dur) = specs.duration_sec
        && dur > 0
        && file_size > 0
    {
        let kbps =
            ((file_size as u128).saturating_mul(8) / ((dur as u128).saturating_mul(1000))) as u32;
        if kbps > 0 {
            specs.bitrate_kbps = Some(kbps);
        }
    }

    specs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(box_type);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn parses_moov_duration_resolution_codecs_fps_and_bitrate() {
        let mut mvhd_payload = vec![0u8; 20];
        mvhd_payload[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd_payload[16..20].copy_from_slice(&125_000u32.to_be_bytes());
        let mvhd = make_box(b"mvhd", &mvhd_payload);

        // Video track: hvc1 1920x1080 @ 60fps
        let mut hdlr_v = vec![0u8; 12];
        hdlr_v[8..12].copy_from_slice(b"vide");
        let mut mdhd_v = vec![0u8; 20];
        mdhd_v[12..16].copy_from_slice(&60_000u32.to_be_bytes());

        let mut stsd_v = vec![0u8; 44];
        stsd_v[4..8].copy_from_slice(&1u32.to_be_bytes());
        stsd_v[8..12].copy_from_slice(&36u32.to_be_bytes());
        stsd_v[12..16].copy_from_slice(b"hvc1");
        stsd_v[40..42].copy_from_slice(&1920u16.to_be_bytes());
        stsd_v[42..44].copy_from_slice(&1080u16.to_be_bytes());

        let mut stts_v = vec![0u8; 16];
        stts_v[4..8].copy_from_slice(&1u32.to_be_bytes());
        stts_v[8..12].copy_from_slice(&7500u32.to_be_bytes());
        stts_v[12..16].copy_from_slice(&1000u32.to_be_bytes());

        let mut stbl_v_payload = Vec::new();
        stbl_v_payload.extend_from_slice(&make_box(b"stsd", &stsd_v));
        stbl_v_payload.extend_from_slice(&make_box(b"stts", &stts_v));
        let minf_v = make_box(b"minf", &make_box(b"stbl", &stbl_v_payload));
        let mut mdia_v_payload = Vec::new();
        mdia_v_payload.extend_from_slice(&make_box(b"hdlr", &hdlr_v));
        mdia_v_payload.extend_from_slice(&make_box(b"mdhd", &mdhd_v));
        mdia_v_payload.extend_from_slice(&minf_v);
        let trak_v = make_box(b"trak", &make_box(b"mdia", &mdia_v_payload));

        // Audio track: mp4a
        let mut hdlr_a = vec![0u8; 12];
        hdlr_a[8..12].copy_from_slice(b"soun");
        let mut stsd_a = vec![0u8; 16];
        stsd_a[4..8].copy_from_slice(&1u32.to_be_bytes());
        stsd_a[8..12].copy_from_slice(&8u32.to_be_bytes());
        stsd_a[12..16].copy_from_slice(b"mp4a");
        let stbl_a = make_box(b"stbl", &make_box(b"stsd", &stsd_a));
        let minf_a = make_box(b"minf", &stbl_a);
        let mut mdia_a_payload = Vec::new();
        mdia_a_payload.extend_from_slice(&make_box(b"hdlr", &hdlr_a));
        mdia_a_payload.extend_from_slice(&minf_a);
        let trak_a = make_box(b"trak", &make_box(b"mdia", &mdia_a_payload));

        let mut moov_payload = Vec::new();
        moov_payload.extend_from_slice(&mvhd);
        moov_payload.extend_from_slice(&trak_v);
        moov_payload.extend_from_slice(&trak_a);

        // 50 MB / 125s => 3200 kbps
        let specs = parse_moov(&moov_payload, 50_000_000);
        assert_eq!(specs.duration_sec, Some(125));
        assert_eq!(specs.width, Some(1920));
        assert_eq!(specs.height, Some(1080));
        assert_eq!(specs.video_codec.as_deref(), Some("HEVC (H.265)"));
        assert_eq!(specs.audio_codec.as_deref(), Some("AAC"));
        assert_eq!(specs.fps, Some(60.0));
        assert_eq!(specs.bitrate_kbps, Some(3200));
    }
}

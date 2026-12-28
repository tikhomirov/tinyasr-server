use anyhow::{bail, Context, Result};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::default::{get_codecs, get_probe};

const TARGET_RATE: u32 = 16_000;

/// Decode any audio bytes to 16 kHz mono f32 samples.
pub fn decode_to_pcm16k(data: &[u8]) -> Result<Vec<f32>> {
    let cursor = std::io::Cursor::new(data.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut hint = Hint::new();
    if data.len() > 12 {
        if &data[0..4] == b"RIFF" {
            hint.with_extension("wav");
        } else if &data[0..3] == b"ID3" || (data[0] == 0xFF && (data[1] & 0xE0) == 0xE0) {
            hint.with_extension("mp3");
        } else if &data[0..4] == b"OggS" {
            hint.with_extension("ogg");
        } else if &data[0..4] == b"fLaC" {
            hint.with_extension("flac");
        }
    }

    let probed = get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("unsupported audio format")?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .context("no audio track")?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    let mut decoder = get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .context("unsupported codec")?;

    let src_rate = codec_params.sample_rate.unwrap_or(48_000);
    let src_channels = codec_params.channels.map(|c| c.count()).unwrap_or(1);

    let mut interleaved: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(a) => a,
            Err(SymphoniaError::DecodeError(_)) => continue, // skip corrupt packets
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        let n_frames = decoded.capacity() as u64;
        let mut sample_buf = SampleBuffer::<f32>::new(n_frames, spec);
        sample_buf.copy_interleaved_ref(decoded);
        interleaved.extend_from_slice(sample_buf.samples());
    }

    if interleaved.is_empty() {
        bail!("no audio samples decoded");
    }

    // Interleaved -> mono
    let mono: Vec<f32> = if src_channels == 1 {
        interleaved
    } else {
        interleaved
            .chunks(src_channels)
            .map(|frame| frame.iter().sum::<f32>() / src_channels as f32)
            .collect()
    };

    Ok(resample_linear(&mono, src_rate, TARGET_RATE))
}

/// Linear-interpolation resampler — good enough for speech at 16 kHz.
fn resample_linear(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = ((input.len() as f64) / ratio) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos as usize;
        let frac = (pos - idx as f64) as f32;
        let a = input[idx.min(input.len() - 1)];
        let b = input[(idx + 1).min(input.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

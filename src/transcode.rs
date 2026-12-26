//! Turns the AAC audio SoundCloud streams (fragmented MP4) into MP3 bytes, so tracks that
//! have no MP3 version can still be saved as an MP3 file. The same path puts an equalizer
//! preset on a download.

use std::io::Cursor;

use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, InterleavedPcm, MonoPcm, Quality};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

/// The equalizer a download is saved with: the band gains and the preset's character.
pub type Sound = ([f32; crate::eq::BANDS], crate::eq::Character);

/// `audio` is a whole MP3 (`extension` "mp3"), or a whole MP4 stream ("mp4"): the init
/// segment followed by every media segment.
pub fn to_mp3(
    audio: Vec<u8>,
    extension: &str,
    sound: Option<Sound>,
) -> Result<Vec<u8>, &'static str> {
    let stream = MediaSourceStream::new(
        Box::new(Cursor::new(audio)),
        MediaSourceStreamOptions::default(),
    );
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| "unreadable audio")?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err("no audio track");
    };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|_| "unsupported audio")?;

    let mut encoder: Option<(mp3lame_encoder::Encoder, usize)> = None;
    let mut equalizer: Option<crate::eq::Equalizer> = None;
    let mut out: Vec<u8> = Vec::new();
    let mut samples: Vec<f32> = Vec::new();
    let mut left: Vec<i16> = Vec::new();
    let mut stereo: Vec<i16> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(_) => return Err("audio ended unexpectedly"),
        };
        if packet.track_id != track_id {
            continue;
        }
        let Ok(buffer) = decoder.decode(&packet) else {
            continue;
        };
        let rate = buffer.spec().rate();
        let channels = buffer.spec().channels().count();
        if rate == 0 || channels == 0 {
            continue;
        }
        if encoder.is_none() {
            let mut builder = Builder::new().ok_or("encoder unavailable")?;
            let used = channels.min(2);
            builder
                .set_num_channels(used as u8)
                .map_err(|_| "encoder rejected the audio")?;
            builder
                .set_sample_rate(rate)
                .map_err(|_| "encoder rejected the audio")?;
            builder
                .set_brate(Bitrate::Kbps192)
                .map_err(|_| "encoder rejected the audio")?;
            builder
                .set_quality(Quality::Good)
                .map_err(|_| "encoder rejected the audio")?;
            encoder = Some((builder.build().map_err(|_| "encoder rejected the audio")?, used));
        }
        let (lame, used) = encoder.as_mut().expect("encoder was just made");
        samples.clear();
        buffer.copy_to_vec_interleaved(&mut samples);
        if let Some((gains, character)) = sound {
            let eq = equalizer.get_or_insert_with(|| {
                crate::eq::Equalizer::with(rate, channels, gains, character)
            });
            if !eq.idle() {
                for (index, sample) in samples.iter_mut().enumerate() {
                    // The player's limiter, so a big boost bends instead of clipping.
                    *sample = crate::audio::limit(eq.process(index % channels, *sample));
                }
            }
        }
        let pcm = |value: f32| (value.clamp(-1., 1.) * 32767.) as i16;
        let written = if *used == 1 {
            left.clear();
            left.extend(samples.iter().step_by(channels).map(|v| pcm(*v)));
            out.reserve(mp3lame_encoder::max_required_buffer_size(left.len()));
            lame.encode(MonoPcm(&left), out.spare_capacity_mut())
        } else {
            stereo.clear();
            for frame in samples.chunks_exact(channels) {
                stereo.push(pcm(frame[0]));
                stereo.push(pcm(frame[1]));
            }
            out.reserve(mp3lame_encoder::max_required_buffer_size(stereo.len() / 2));
            lame.encode(InterleavedPcm(&stereo), out.spare_capacity_mut())
        }
        .map_err(|_| "encoding failed")?;
        // The encoder initialised exactly `written` bytes of the spare capacity.
        unsafe { out.set_len(out.len() + written) };
    }
    let (mut lame, _) = encoder.ok_or("no audio")?;
    out.reserve(7200);
    let written = lame
        .flush::<FlushNoGap>(out.spare_capacity_mut())
        .map_err(|_| "encoding failed")?;
    unsafe { out.set_len(out.len() + written) };
    Ok(out)
}

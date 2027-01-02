use super::*;

/// What the website's playback reports say about a track, beyond what the player knows.
#[derive(Clone, Default)]
pub struct PlayInfo {
    pub authorization: Option<String>,
    pub policy: Option<String>,
    pub monetization_model: Option<String>,
    pub owner: Option<u64>,
    pub preset: Option<String>,
}

#[derive(Deserialize)]
struct RawPlayInfo {
    track_authorization: Option<String>,
    policy: Option<String>,
    monetization_model: Option<String>,
    user_id: Option<u64>,
    media: Option<RawMedia>,
}

impl Session {
    pub fn play_info(&self, track_id: u64) -> Result<PlayInfo, ApiError> {
        let raw: RawPlayInfo = self.get(&format!("/tracks/{track_id}"))?;
        Ok(PlayInfo {
            authorization: raw.track_authorization,
            policy: raw.policy,
            monetization_model: raw.monetization_model,
            owner: raw.user_id,
            preset: raw
                .media
                .and_then(|media| pick_transcoding(media.transcodings))
                .and_then(|transcoding| transcoding.preset),
        })
    }

    /// Sends one playback event to the address the website reports its own plays to.
    /// The access token travels in the body, as it does there.
    pub fn send_play_event(
        &self,
        payload: &serde_json::Value,
        sent_at: &str,
    ) -> Result<(), ApiError> {
        let client_id = self.client_id(None)?;
        let body = serde_json::json!({
            "events": [{ "event": "audio", "version": "v1.27.47", "payload": payload }],
            "sent_at": sent_at,
            "auth_token": self.access()?,
        });
        let mut request = http::agent()
            .post(format!("{API}/me?client_id={client_id}"))
            .config()
            .http_status_as_error(false)
            .build()
            .header("Content-Type", "text/plain;charset=UTF-8")
            .header("Origin", SITE)
            .header("Referer", "https://soundcloud.com/");
        if let Some(guard) = crate::token::load_cookie() {
            request = request.header("x-datadome-clientid", guard);
        }
        let mut response = request.send(body.to_string()).map_err(http::error)?;
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            // The answer usually says what was wrong. The token is kept out of the log.
            let answer = response.body_mut().read_to_string().unwrap_or_default();
            let answer: String = answer
                .replace(self.access()?.as_str(), "<token>")
                .chars()
                .take(400)
                .collect();
            log!("play report refused with {status}: {answer}");
            Err(ApiError::Status(status))
        }
    }
}

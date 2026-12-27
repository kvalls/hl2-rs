//! What each map load took, kept in its row of the campaign report's history (a later load
//! replaces the active map's metadata).
use super::Campaign;
use crate::rendering::variant_warmup::PipelineBacklog;
use std::time::Instant;

/// Frames an installed map draws before an empty pipeline backlog counts: rendering lags the
/// main world by a frame.
const FIRST_FRAMES: u8 = 2;

/// The load whose first frames are still being drawn.
pub(super) struct Settling {
    requested: Instant,
    frames: u8,
}

fn note(campaign: &mut Campaign, step: &str, ms: f64) {
    campaign.metadata["loading_ms"][step] = ms.into();
    if let Some(row) = campaign.history.last_mut() {
        row["loading_ms"][step] = ms.into();
    }
}

/// The install times and the time from the load request to an installed map.
pub(super) fn installed(
    campaign: &mut Campaign,
    requested: Instant,
    install: crate::map_install::InstallTimes,
) {
    for (step, ms) in install {
        note(campaign, &step, ms);
    }
    note(campaign, "request_to_installed_ms", since(requested));
    let loading = campaign.metadata["loading_ms"].clone();
    if let Some(row) = campaign.history.last_mut() {
        row["loading_ms"] = loading;
    }
    campaign.settling = Some(Settling {
        requested,
        frames: 0,
    });
}

/// Notes when the installed map has drawn its warm-up and left no pipeline to compile: the end
/// of the loading screen, and for a menu background the end of its slow first frames.
pub(super) fn settle(campaign: &mut Campaign, backlog: Option<&PipelineBacklog>) {
    let Some(settling) = campaign.settling.as_mut() else {
        return;
    };
    settling.frames = settling.frames.saturating_add(1);
    let compiling = backlog.is_some_and(|b| b.waiting() > 0 || b.warming());
    if settling.frames <= FIRST_FRAMES || compiling || campaign.reveal.is_some() {
        return;
    }
    let ms = since(settling.requested);
    campaign.settling = None;
    note(campaign, "request_to_settled_ms", ms);
}

fn since(requested: Instant) -> f64 {
    requested.elapsed().as_secs_f64() * 1000.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_load_keeps_its_times_and_settles_once_nothing_is_left_to_compile() {
        let mut campaign = Campaign {
            history: vec![serde_json::json!({"to":"a"}), serde_json::json!({"to":"b"})],
            ..Default::default()
        };
        campaign.metadata["loading_ms"]["world"] = 5.0.into();
        installed(&mut campaign, Instant::now(), Default::default());
        let backlog = PipelineBacklog::default();
        backlog.set_waiting(1);
        for _ in 0..5 {
            settle(&mut campaign, Some(&backlog));
        }
        assert!(campaign.history[1]["loading_ms"]["request_to_settled_ms"].is_null());
        backlog.set_waiting(0);
        settle(&mut campaign, Some(&backlog));
        assert!(campaign.settling.is_none());
        let row = &campaign.history[1]["loading_ms"];
        assert_eq!(row["world"], 5.0);
        assert!(row["request_to_settled_ms"].is_f64());
        assert!(campaign.history[0]["loading_ms"].is_null());
    }
}

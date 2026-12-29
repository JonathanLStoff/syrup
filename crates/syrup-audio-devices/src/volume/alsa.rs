use alsa::mixer::{Mixer, Selem};

const CONTROLS: [&str; 4] = ["Master", "PCM", "Speaker", "Headphone"];

/// Runs `work` with the main control of the default card.
fn with<R>(work: impl FnOnce(&Selem<'_>) -> Option<R>) -> Option<R> {
    let mixer = Mixer::new("default", false).ok()?;
    let controls: Vec<Selem<'_>> = mixer.iter().filter_map(Selem::new).collect();
    let named = |name: &&'static str| {
        let is_same = |control: &&Selem<'_>| {
            control.has_playback_volume() && control.get_id().get_name() == Ok(*name)
        };
        controls.iter().find(is_same)
    };
    work(CONTROLS.iter().find_map(named)?)
}

pub(super) fn get() -> Option<f32> {
    with(|control| {
        let (least, most) = control.get_playback_volume_range();
        let channel = alsa::mixer::SelemChannelId::mono();
        let level = control.get_playback_volume(channel).ok()?;
        (most > least).then(|| (level - least) as f32 / (most - least) as f32)
    })
}

pub(super) fn set(level: f32) -> Option<()> {
    with(|control| {
        let (least, most) = control.get_playback_volume_range();
        let level = least + (f64::from(level) * (most - least) as f64).round() as i64;
        control.set_playback_volume_all(level).ok()
    })
}

pub(super) fn is_muted() -> Option<bool> {
    with(|control| {
        let channel = alsa::mixer::SelemChannelId::mono();
        control
            .has_playback_switch()
            .then(|| control.get_playback_switch(channel).ok())?
            .map(|is_on| is_on == 0)
    })
}

pub(super) fn set_muted(is_muted: bool) -> Option<()> {
    with(|control| {
        let is_on = i32::from(!is_muted);
        control.has_playback_switch().then_some(())?;
        control.set_playback_switch_all(is_on).ok()
    })
}

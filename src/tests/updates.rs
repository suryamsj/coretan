//! Pemberitahuan versi baru dan pengaturannya.
use super::*;
use crate::app::{Dialog, Tab};
use crate::command::Command;
use crate::platform::update::{State, Updater};

fn with(state: State) -> H {
    let mut h = harness(demo());
    h.state_mut().updates = Some(Updater::new(&std::env::temp_dir()));
    h.state().updates.as_ref().unwrap().set(state);
    h.run_steps(3);
    h
}

fn ready() -> State {
    State::Ready("9.8.7".into(), "nggak-ada".into())
}

#[test]
fn a_ready_update_can_wait() {
    let mut h = with(ready());
    assert!(h.query_by_label("Coretan 9.8.7 is ready").is_some());
    shot(&mut h, "update.png");
    h.get_by_label("Later").click();
    h.run_steps(3);
    assert!(h.query_by_label("Coretan 9.8.7 is ready").is_none() && !h.state().relaunch);
}

/// Yang belum disimpan ditanya dulu, dan batal berarti nggak jadi dibuka ulang.
#[test]
fn restarting_asks_about_unsaved_work() {
    let mut h = with(ready());
    shape(&mut h, ShapeKind::Star, 0.0, 0.0, 100.0, 100.0);
    h.get_by_label("Restart and update").click();
    h.run_steps(3);
    assert!(h.state().relaunch && h.state().session.pending.is_some());
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(!h.state().relaunch && h.state().session.pending.is_none());
}

#[test]
fn settings_show_every_stage() {
    let states = [
        (State::Current, "Check now"),
        (State::Downloading("9.8.7".into(), 0.42), "Check now"),
        (ready(), "Restart and update"),
        (State::ByHand("9.8.7".into()), "Open the download page"),
        (State::Failed("offline".into()), "Check now"),
    ];
    for (i, (state, button)) in states.into_iter().enumerate() {
        let mut h = with(state);
        h.state_mut().dialog = Some(Dialog::Settings(Tab::Updates));
        h.run_steps(3);
        assert!(h.query_by_label(button).is_some(), "{button}");
        shot(&mut h, &format!("update-settings-{i}.png"));
    }
}

/// Hasil `cargo run` dan tes nggak pernah menghubungi GitHub sendiri.
#[test]
fn only_installed_copies_look_by_themselves() {
    let mut h = with(State::Idle);
    assert!(h.state().prefs.updates);
    h.run_steps(5);
    assert_eq!(h.state().updates.as_ref().unwrap().state(), State::Idle);
    h.state_mut().updates = None;
    let ctx = h.ctx.clone();
    assert!(!h.state().status(&ctx, Command::Updates).enabled);
}

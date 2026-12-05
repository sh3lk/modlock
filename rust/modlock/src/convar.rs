//! convar reads console variables from a player's client, including the hero
//! the player last chose in their hideout, and delivers each answer in a
//! later frame.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use crate::generated::{ConvarAnsweredEvent, ConvarMiss};
use crate::runtime::soon;
use crate::Player;

/// HIDEOUT_HERO_CONVAR is the client console variable holding the hero ID the
/// player last selected in their hideout.
pub const HIDEOUT_HERO_CONVAR: &str = "citadel_hideout_hero_id";

/// PREFERRED_HERO_TIMEOUT is how long preferred_hero_later waits when given a
/// zero timeout.
const PREFERRED_HERO_TIMEOUT: Duration = Duration::from_secs(10);

/// Done ends one started console variable query on the mod.
type Done = Box<dyn FnOnce(&mut dyn Any, Result<String, ConvarMiss>)>;

thread_local! {
    /// WAITING maps each started query's number to its completion callback.
    static WAITING: RefCell<HashMap<u64, Done>> = RefCell::default();
}

/// hero_of parses a hideout hero console variable value as a positive hero ID.
/// It accepts only canonical decimal positive integers in 1..=u32::MAX,
/// rejecting leading zeros, signs, whitespace, zero and overflow.
pub fn hero_of(value: &str) -> Option<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|&hero| hero > 0 && hero.to_string() == value)
}

/// query_convar_later asks player's client for the value of console variable
/// name and returns at once; done runs on the mod in a later frame with
/// Ok(value) or Err(miss). A zero timeout waits the host's longest, 30
/// seconds. When the host refuses to start the query, done runs on the next
/// frame with Err(ConvarMiss::Unavailable).
pub fn query_convar_later<M: 'static>(
    player: Player,
    name: &str,
    timeout: Duration,
    done: impl FnOnce(&mut M, Result<String, ConvarMiss>) + 'static,
) {
    let erased: Done = Box::new(move |m, answer| {
        if let Some(m) = m.downcast_mut::<M>() {
            done(m, answer);
        }
    });
    let milliseconds = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    let Some(query) = player.start_convar_query(name, milliseconds) else {
        soon(move |m| erased(m, Err(ConvarMiss::Unavailable)));
        return;
    };
    WAITING.with(|waiting| waiting.borrow_mut().insert(query, erased));
}

/// preferred_hero_later asks player's client for the hero they last chose in
/// their hideout and calls done in a later frame with its numeric hero ID, or
/// None when the client refuses, times out, returns an invalid value, or the
/// player leaves. A zero timeout waits 10 seconds.
pub fn preferred_hero_later<M: 'static>(
    player: Player,
    timeout: Duration,
    done: impl FnOnce(&mut M, Option<u32>) + 'static,
) {
    let wait = if timeout.is_zero() {
        PREFERRED_HERO_TIMEOUT
    } else {
        timeout
    };
    query_convar_later(player, HIDEOUT_HERO_CONVAR, wait, move |m, answer| {
        let hero = answer.ok().and_then(|value| hero_of(&value));
        done(m, hero);
    });
}

/// answered ends the started console variable query event names, once. A
/// number the mod no longer waits for is ignored.
pub(crate) fn answered(m: &mut dyn Any, event: ConvarAnsweredEvent) {
    let Some(done) = WAITING.with(|waiting| waiting.borrow_mut().remove(&event.query)) else {
        return;
    };
    if event.miss != ConvarMiss::None {
        done(m, Err(event.miss));
        return;
    }
    done(m, Ok(event.value));
}

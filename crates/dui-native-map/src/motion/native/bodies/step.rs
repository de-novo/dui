//! A step of 1/120 second of UIKit's physics: the speeds, the places, and the stops on the
//! way. docs/en/platform-inventory.md says how this was measured.
use super::super::Read;
use super::super::table::{Math, gap};
use super::impact::{Contact, Press, STOPPED, moved};
use super::{State, World};

pub(super) const STEP: f64 = 1. / 120.;
/// How often the pushes of all contacts and attachments are found again.
const TURNS: usize = 8;
/// How often what lies in each other is pushed apart, in a step and where an item is stopped.
const LYING_TURNS: usize = 3;
const STOPPED_TURNS: usize = 20;
/// How often one contact stops its items in a step.
const STOPS: usize = 8;

/// The first contact that stops an item before the end of the step, and when.
fn first_stop(
    math: Math,
    world: &mut World,
    contacts: &[Contact],
    seen: &[usize],
    done: &[f64],
) -> Read<Option<(usize, f64)>> {
    let mut first: Option<(usize, f64)> = None;
    for (index, contact) in contacts.iter().enumerate() {
        if !contact.stops || seen[index] >= STOPS {
            continue;
        }
        let from = contact
            .bodies()
            .fold(0_f64, |most, body| most.max(done[body]));
        if let Some(at) = contact.time_to(math, world, STEP, from)?
            && !first.is_some_and(|(_, first)| first <= at)
        {
            first = Some((index, at));
        }
    }
    Ok(first)
}

/// Stops the items of a contact where they are at that time, with what else they touch
/// there, and lets them move on for the rest of the step.
fn stop(
    math: Math,
    world: &mut World,
    contacts: &[Contact],
    (index, at): (usize, f64),
    done: &mut [f64],
) -> Read<()> {
    let contact = &contacts[index];
    let mut held: Vec<usize> = Vec::new();
    for body in contact.bodies() {
        if !held.contains(&body) {
            moved(&mut world[body], (at - 1.) * STEP);
            held.push(body);
        }
    }
    let mut all = vec![contact];
    for (place, one) in contacts.iter().enumerate() {
        if place == index
            || !one.stops
            || !one.bodies().any(|body| contact.holds(body))
            || one.bodies().any(|body| done[body] > at)
        {
            continue;
        }
        let others: Vec<usize> = one.bodies().filter(|body| !held.contains(body)).collect();
        for &body in &others {
            moved(&mut world[body], (at - 1.) * STEP);
        }
        let touched = one.touches(math, world)?;
        for &body in &others {
            if touched {
                held.push(body);
            } else {
                moved(&mut world[body], (1. - at) * STEP);
            }
        }
        if touched {
            all.push(one);
        }
    }
    for _ in 0..STOPPED_TURNS {
        let mut rests = true;
        for one in &all {
            rests &= one.apart(math, world, STOPPED)?;
        }
        if rests {
            break;
        }
    }
    let mut presses: Vec<(&Contact, Press)> = all
        .into_iter()
        .map(|one| Ok((one, one.impact(math, world)?)))
        .collect::<Read<_>>()?;
    for _ in 0..TURNS {
        for (_, press) in &mut presses {
            press.turn(world);
        }
    }
    for (one, press) in &presses {
        one.check(world, press)?;
    }
    for body in held {
        moved(&mut world[body], (1. - at) * STEP);
        done[body] = at;
    }
    Ok(())
}

/// Where more than two contacts hang together, the order in which UIKit solves them counts,
/// and was measured only for one pair of moving items among them.
fn crowded<'a>(touched: impl Iterator<Item = &'a Contact>) -> bool {
    let mut heaps: Vec<Vec<&Contact>> = Vec::new();
    for contact in touched {
        let (near, mut far): (Vec<_>, Vec<_>) = heaps.into_iter().partition(|heap| {
            heap.iter()
                .any(|one| one.bodies().any(|body| contact.holds(body)))
        });
        let mut heap: Vec<_> = near.into_iter().flatten().collect();
        heap.push(contact);
        far.push(heap);
        heaps = far;
    }
    heaps.iter().any(|heap| {
        heap.len() > 2 && heap.iter().filter(|one| one.bodies().count() > 1).count() > 1
    })
}

pub(super) fn step(math: Math, state: &mut State) -> Read<()> {
    let State {
        world,
        parts,
        joints,
        contacts,
        ..
    } = state;
    let moving: Vec<usize> = (0..world.len())
        .filter(|&body| !world[body].anchored && world[body].group.is_none())
        .collect();
    for force in parts.iter().flat_map(|part| &part.forces) {
        force.act(math, world)?;
    }
    for &body in &moving {
        let body = &mut world[body];
        let slows = 1. / (1. + STEP * body.resistance);
        body.speed = body.speed.map(|part| part * slows);
        body.spin = if body.turns {
            body.spin / (1. + STEP * body.angular_resistance)
        } else {
            0.
        };
    }
    let mut presses = Vec::new();
    for (index, contact) in contacts.iter_mut().enumerate() {
        if let Some(press) = contact.begin(math, world)? {
            presses.push((index, press));
        }
    }
    if crowded(presses.iter().map(|(index, _)| &contacts[*index])) {
        return gap("stackedContact");
    }
    let held: Vec<usize> = parts.iter().flat_map(|part| part.joints.clone()).collect();
    for &joint in &held {
        joints[joint].begin(math, world, STEP);
    }
    for _ in 0..TURNS {
        for &joint in &held {
            joints[joint].turn(world);
        }
        for (_, press) in &mut presses {
            press.turn(world);
        }
    }
    for (index, press) in &presses {
        contacts[*index].check(world, press)?;
    }
    for &body in &moving {
        moved(&mut world[body], STEP);
    }
    for _ in 0..LYING_TURNS {
        let mut rests = true;
        for contact in contacts.iter() {
            rests &= contact.lying(math, world)?;
        }
        for &joint in &held {
            rests &= joints[joint].settle(math, world);
        }
        if rests {
            break;
        }
    }
    let mut seen = vec![0; contacts.len()];
    let mut done = vec![0.; world.len()];
    while let Some(next) = first_stop(math, world, contacts, &seen, &done)? {
        seen[next.0] += 1;
        stop(math, world, contacts, next, &mut done)?;
    }
    Ok(())
}

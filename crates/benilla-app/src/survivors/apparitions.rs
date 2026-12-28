//! Shadow Word: Pain sends an independent, player-rigged projection to the victim.
use super::{
    abilities::{Hit, PendingHits},
    enemies::Enemy,
    hero::Hero,
    styles::{SHADE, SHADOW_BLAST, SHADOW_COLOR},
    units::{self, Fx},
    Run, RunEntity,
};
use crate::{
    aura_visual::AuraNodes,
    creature_anim::{MovementState, SpellVisuals},
    net::{Guid, NetEntity, ObjectStore, ScriptedFacing},
    ui_action::Spells,
};
use benilla_protocol::messages::ObjectFields;
use benilla_world::model_fade::APPEAR_FADE_SECS;
use bevy::prelude::*;

#[derive(Component, Clone, Copy)]
pub(super) struct Flight {
    pub target: Entity,
    pub power: f32,
    pub expires: f32,
}

fn shadowform(
    catalog: &benilla_formats::SpellCatalog,
    visuals: &benilla_formats::SpellVisualCatalog,
    now: f32,
) -> Option<AuraNodes> {
    let state = visuals.stages(catalog.get(SHADE)?.visual)?.state;
    Some(AuraNodes::settled(SHADE, visuals.kit(state)?, now))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn travel(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut pending: ResMut<PendingHits>,
    spells: Option<Res<Spells>>,
    visuals: Option<Res<SpellVisuals>>,
    player: Query<(&Transform, &ObjectStore, &units::GearDisplays), (With<Hero>, Without<Flight>)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Flight>>,
    mut flights: Query<(Entity, &mut Flight, &mut Transform)>,
    mut fx: Fx,
) {
    if run.dead_t.is_some()
        || (run.projections.is_empty() && run.returning.is_empty() && flights.is_empty())
    {
        return;
    }
    let Ok((origin, store, appearance)) = player.single() else {
        return;
    };
    let now = run.elapsed;
    let secs = time.elapsed_secs();
    let new = std::mem::take(&mut run.projections)
        .into_iter()
        .map(|(e, p)| (e, p, origin.translation, now + 1.5));
    for (target, power, pos, expires) in new.chain(std::mem::take(&mut run.returning)) {
        // Keep travel and damage when a partial client has no Shadowform kit.
        // Rendering a second opaque copy of the hero would obscure the player.
        let flight = Flight {
            target,
            power,
            expires,
        };
        let Some(nodes) = spells
            .as_ref()
            .zip(visuals.as_ref())
            .and_then(|(sp, v)| shadowform(&sp.catalog, &v.0, secs))
        else {
            commands.spawn((RunEntity, flight, Transform::from_translation(pos)));
            continue;
        };
        let serial = run.guid();
        let mut clone = store.clone();
        // Preserve the player's equipment and appearance, never their mount or buffs.
        let mut pairs = vec![
            (0, serial as u32),
            (1, (serial >> 32) as u32),
            (133, 0),
            (47, SHADE),
            (95, 3),
        ];
        pairs.extend((48..55).map(|slot| (slot, 0)));
        clone.0.merge(ObjectFields::from_pairs(&pairs));
        let facing = enemies.get(target).map_or(origin.rotation, |(_, tf, _)| {
            Quat::from_rotation_y(units::yaw_toward(tf.translation - pos))
        });
        commands.spawn((
            RunEntity,
            Guid(serial),
            NetEntity {
                kind: benilla_protocol::EntityKind::Player,
                display_id: Some(appearance.body),
                scale: 1.,
            },
            clone,
            ScriptedFacing,
            MovementState::default(),
            Transform::from_translation(pos).with_rotation(facing),
            Visibility::default(),
            crate::entities::Arrival(secs - APPEAR_FADE_SECS - 0.05),
            flight,
            nodes,
        ));
    }
    for (id, mut f, mut body) in &mut flights {
        let destination = enemies
            .get(f.target)
            .ok()
            .filter(|a| !a.2.dead)
            .or_else(|| {
                enemies
                    .iter()
                    .filter(|a| !a.2.dead && !a.2.orb())
                    .min_by_key(|a| {
                        (a.1.translation.distance_squared(body.translation) * 10.) as u32
                    })
            });
        let Some((target, tf, en)) = destination else {
            commands.entity(id).try_despawn();
            continue;
        };
        f.target = target;
        let offset = tf.translation - body.translation;
        let step = 68. * time.delta_secs();
        if offset.length() <= step + en.radius || now >= f.expires {
            let mut h = Hit::direct(SHADE, target, f.power, false);
            h.secondary = true;
            h.color = SHADOW_COLOR;
            h.splash = 4.5;
            pending.0.push((now, h));
            fx.impact(target, SHADOW_BLAST);
            commands.entity(id).try_despawn();
        } else {
            body.translation += offset.normalize_or_zero() * step;
            body.rotation = Quat::from_rotation_y(units::yaw_toward(offset));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_visuals_hide_the_clone_but_preserve_its_single_hit() {
        use crate::survivors::{
            abilities::{
                apply_hits,
                tests::{battle, enemy},
            },
            enemies::Rank,
        };
        let mut app = battle(Run::default());
        let id = enemy(&mut app, Vec3::X, Rank::Normal);
        app.world_mut()
            .resource_mut::<Run>()
            .projections
            .push((id, 19.));
        app.add_systems(Update, (travel, apply_hits).chain());
        app.update();
        let w = app.world_mut();
        let mut q = w.query_filtered::<Entity, With<Flight>>();
        let ghost = q.single(w).unwrap();
        assert!(w.get::<NetEntity>(ghost).is_none());
        app.update();
        app.update();
        let w = app.world();
        assert_eq!(q.iter(w).count(), 0);
        assert_eq!(w.get::<Enemy>(id).unwrap().hp, 9981.);
        assert_eq!(w.resource::<Run>().by_spell[&SHADE].hits, 1);
    }

    #[test]
    fn local_shadowform_starts_with_native_tint_and_alpha() {
        let p = benilla_formats::wow_data_or_skip!();
        let mut c = benilla_formats::open_chain(&p).unwrap();
        let s = benilla_formats::load_spell_catalog(&mut c).unwrap();
        let v = benilla_formats::load_spell_visual_catalog(&mut c).unwrap();
        let n = shadowform(&s, &v, 0.1).unwrap();
        assert_eq!(n.head_tint(), Some([39, 0, 66]));
        assert!((crate::aura_visual::root_alpha(Some(&n)) - 0.65).abs() < 0.001);
    }
}

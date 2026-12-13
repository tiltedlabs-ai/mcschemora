use super::{Position, Region, Schematic};

use std::collections::BTreeMap;

fn same_members<K: Ord, T: PartialEq>(
    left: impl Iterator<Item = (K, T)>,
    right: impl Iterator<Item = (K, T)>,
) -> bool {
    let mut groups = BTreeMap::<K, Vec<T>>::new();
    for (key, item) in left {
        groups.entry(key).or_default().push(item);
    }
    for (key, item) in right {
        let Some(items) = groups.get_mut(&key) else {
            return false;
        };
        let Some(i) = items.iter().position(|value| *value == item) else {
            return false;
        };
        items.swap_remove(i);
        if items.is_empty() {
            groups.remove(&key);
        }
    }
    groups.is_empty()
}

impl Region {
    fn entity_contents(&self) -> impl Iterator<Item = ([u64; 3], &super::Compound)> {
        self.entities.iter().map(|e| {
            let p = std::array::from_fn(|i| {
                let x = e.position[i] - f64::from(self.bounds.start[i]);
                if x == 0.0 { 0 } else { x.to_bits() }
            });
            (p, &e.data)
        })
    }

    fn same_retained(&self, other: &Self) -> bool {
        if self.bounds.start == other.bounds.start {
            return self.retained == other.retained;
        }
        let left = &self.retained.spatial;
        let right = &other.retained.spatial;
        self.retained.bedrock == other.retained.bedrock
            && left.len() == right.len()
            && left.iter().all(|(key, value)| {
                let Some(target) = right.get(key) else {
                    return false;
                };
                match key.as_str() {
                    "PendingBlockTicks" | "PendingFluidTicks" => crate::ticks::rebase_ticks(
                        Some(value),
                        self.bounds.start,
                        other.bounds.start,
                    )
                    .is_ok_and(|ticks| ticks == *target),
                    _ => value == target,
                }
            })
    }

    fn same_blocks(&self, other: &Self) -> bool {
        let mut ids = vec![None; self.blocks.palette_len()];
        self.blocks
            .indexed_iter()
            .zip(other.blocks.indexed_iter())
            .all(|((p, a), (q, b))| {
                if self.relative(p) != other.relative(q) {
                    return false;
                }
                let mapped = &mut ids[a as usize];
                if let Some(id) = *mapped {
                    return id == b;
                }
                *mapped = Some(b);
                self.blocks.palette_entry(a) == other.blocks.palette_entry(b)
            })
    }

    fn relative(&self, p: &Position) -> [i64; 3] {
        std::array::from_fn(|i| i64::from(p[i]) - i64::from(self.bounds.start[i]))
    }

    fn minimum(&self) -> [i64; 3] {
        std::array::from_fn(|i| i64::from(self.origin[i]) + i64::from(self.bounds.start[i]))
    }
}

impl PartialEq for Region {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || self.bounds.size == other.bounds.size
                && self.blocks.len() == other.blocks.len()
                && self.block_entities.len() == other.block_entities.len()
                && self.entities.len() == other.entities.len()
                && self.same_retained(other)
                && match (&self.present, &other.present) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a
                        .iter()
                        .map(|p| self.relative(p))
                        .eq(b.iter().map(|p| other.relative(p))),
                    (Some(mask), None) | (None, Some(mask)) => {
                        self.bounds.volume() == Ok(mask.len())
                    }
                }
                && self.same_blocks(other)
                && self
                    .block_entities
                    .iter()
                    .map(|(p, nbt)| (self.relative(p), nbt))
                    .eq(other
                        .block_entities
                        .iter()
                        .map(|(p, nbt)| (other.relative(p), nbt)))
                && same_members(self.entity_contents(), other.entity_contents())
    }
}

impl PartialEq for Schematic {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        if self.edition != other.edition || self.regions.len() != other.regions.len() {
            return false;
        }
        fn layout(scene: &Schematic) -> impl Iterator<Item = ([i64; 3], &Region)> {
            let start = scene
                .regions
                .values()
                .map(Region::minimum)
                .min()
                .unwrap_or_default();
            scene.regions.values().map(move |region| {
                let p = region.minimum();
                (std::array::from_fn(|i| p[i] - start[i]), region)
            })
        }
        same_members(layout(self), layout(other))
    }
}

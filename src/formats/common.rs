use crate::{
    Result,
    model::*,
    nbt::{Tag as V, *},
};
use std::collections::BTreeMap;

pub(super) fn block_tag(b: &Block, data_version: i32) -> V {
    let (name, properties) = if data_version >= 5006 {
        ("id", "properties")
    } else {
        ("Name", "Properties")
    };
    let mut c = Compound::from([(name.into(), s(&b.id))]);
    if !b.properties.is_empty() {
        c.insert(
            properties.into(),
            V::Compound(
                b.properties
                    .iter()
                    .map(|(k, v)| (k.clone(), s(v)))
                    .collect(),
            ),
        );
    }
    V::Compound(c)
}

pub(super) fn read_palette(entries: &[V], blocks: &mut BlockStorage) -> Result<Vec<Option<u32>>> {
    let air = Block::air();
    entries
        .iter()
        .map(|v| {
            let block = tag_block(v)?;
            Ok((block != air).then(|| blocks.intern(&block)))
        })
        .collect()
}

fn tag_block(v: &V) -> Result<Block> {
    let c = compound(v)?;
    let (name, properties) = match (c.contains_key("Name"), c.contains_key("id")) {
        (true, true) => return Err("Ambiguous block palette entry".into()),
        (true, false) => ("Name", "Properties"),
        (false, true) => ("id", "properties"),
        _ => return Err("Missing block palette identifier".into()),
    };
    if c.contains_key(if properties == "Properties" {
        "properties"
    } else {
        "Properties"
    }) {
        return Err("Inconsistent block palette property keys".into());
    }
    let mut props = BTreeMap::new();
    if let Some(v) = c.get(properties) {
        for (k, v) in compound(v)? {
            props.insert(k.clone(), string(v)?.into());
        }
    }
    Block::new(string(get(c, name)?)?, props)
}

pub(super) fn palette(r: &Region) -> (Vec<Block>, BTreeMap<Block, usize>) {
    let mut blocks = vec![Block::air()];
    let mut ids = BTreeMap::from([(Block::air(), 0)]);
    for b in r.blocks.states() {
        if !ids.contains_key(b) {
            let n = blocks.len();
            ids.insert(b.clone(), n);
            blocks.push(b.clone());
        }
    }
    (blocks, ids)
}

pub(super) fn bytes(v: &V) -> Result<Vec<u8>> {
    if let V::ByteArray(a) = v {
        Ok(a.iter().map(|&v| v as u8).collect())
    } else {
        Err("Expected NBT byte array".into())
    }
}

pub(super) fn block_entities(r: &Region, start: Position, wrapped: bool) -> V {
    V::List(
        r.block_entities
            .iter()
            .map(|(&p, data)| {
                let p = std::array::from_fn(|i| p[i] - start[i]);
                let mut data = data.clone();
                if wrapped {
                    let id = data.remove("id").unwrap_or_else(|| s("minecraft:unknown"));
                    data.remove("x");
                    data.remove("y");
                    data.remove("z");
                    c([
                        ("Pos", int_array(p)),
                        ("Id", id),
                        ("Data", V::Compound(data)),
                    ])
                } else {
                    for (k, v) in ["x", "y", "z"].into_iter().zip(p) {
                        data.insert(k.into(), V::Int(v));
                    }
                    V::Compound(data)
                }
            })
            .collect(),
    )
}

pub(super) fn entities(r: &Region, start: Position, kind: &str) -> Result<V> {
    let mut offset = [0; 3];
    for i in 0..3 {
        offset[i] = start[i].checked_neg().ok_or("Entity coordinate overflow")?;
    }
    let transform = crate::transform::Transform::move_by(offset);
    Ok(V::List(
        r.entities
            .iter()
            .map(|e| {
                let p = std::array::from_fn(|i| e.position[i] - start[i] as f64);
                let mut data = e.data.clone();
                if kind != "mcstructure" {
                    transform.entity_data(&mut data, p, false, 0)?;
                }
                Ok(if kind == "schem" {
                    entity_defaults(&mut data, 0)?;
                    let id = data.remove("id").unwrap_or_else(|| s("minecraft:pig"));
                    data.remove("Pos");
                    c([
                        ("Pos", double_list(p)),
                        ("Id", id),
                        ("Data", V::Compound(data)),
                    ])
                } else if kind == "nbt" {
                    data.insert("Pos".into(), double_list(p));
                    c([
                        ("pos", double_list(p)),
                        ("blockPos", ints(p.map(|n| n.floor() as i32))),
                        ("nbt", V::Compound(data)),
                    ])
                } else {
                    let position = if kind == "mcstructure" && e.position_float {
                        V::List(p.into_iter().map(|n| V::Float(n as f32)).collect())
                    } else {
                        double_list(p)
                    };
                    data.insert("Pos".into(), position);
                    V::Compound(data)
                })
            })
            .collect::<Result<_>>()?,
    ))
}

fn entity_defaults(data: &mut Compound, depth: usize) -> Result<()> {
    if depth > 32 {
        return Err("Entity passenger depth exceeded".into());
    }
    data.entry("Rotation".into())
        .or_insert_with(|| V::List(vec![V::Float(0.), V::Float(0.)]));
    if let Some(value) = data.get_mut("Passengers") {
        let V::List(passengers) = value else {
            return Err("Passengers must be a list".into());
        };
        for value in passengers {
            let V::Compound(passenger) = value else {
                return Err("Passenger must be a compound".into());
            };
            entity_defaults(passenger, depth + 1)?;
        }
    }
    Ok(())
}

pub(super) fn read_entities(
    root: &Compound,
    key: &str,
    r: &mut Region,
    schematic: &mut Schematic,
    kind: &str,
) -> Result<()> {
    if let Some(value) = root.get(key) {
        for v in list(value)? {
            let e = compound(v)?;
            let (p, mut data) = if kind == "schem" {
                let mut d = if let Some(v) = e.get("Data") {
                    compound(v)?.clone()
                } else {
                    e.clone()
                };
                d.insert("id".into(), get(e, "Id")?.clone());
                (doubles(get(e, "Pos")?)?, d)
            } else if kind == "nbt" {
                (doubles(get(e, "pos")?)?, compound(get(e, "nbt")?)?.clone())
            } else {
                (doubles(get(e, "Pos")?)?, e.clone())
            };
            data.remove("Pos");
            r.entities.push(Entity {
                reference: schematic.next_entity,
                position_float: matches!(e.get("Pos"), Some(V::List(v)) if matches!(v.first(), Some(V::Float(_)))),
                position: p,
                data,
            });
            schematic.next_entity += 1;
        }
    }
    Ok(())
}

pub(super) fn read_block_entities(
    root: &Compound,
    key: &str,
    r: &mut Region,
    wrapped: bool,
) -> Result<()> {
    if let Some(v) = root.get(key) {
        for v in list(v)? {
            let c = compound(v)?;
            let (mut p, mut data) = if wrapped {
                let mut data = if let Some(v) = c.get("Data") {
                    compound(v)?.clone()
                } else {
                    c.clone()
                };
                data.insert("id".into(), get(c, "Id")?.clone());
                (xyz(get(c, "Pos")?)?, data)
            } else {
                (xyz(v)?, c.clone())
            };
            for k in ["Pos", "Id", "x", "y", "z"] {
                data.remove(k);
            }
            for (i, coordinate) in p.iter_mut().enumerate() {
                *coordinate = coordinate
                    .checked_add(r.bounds.start[i])
                    .ok_or("Block entity coordinate overflow")?;
            }
            if !r.bounds.contains(p) {
                return Err(format!("Block entity at {p:?} is outside bounds"));
            }
            r.block_entities.insert(p, data);
        }
    }
    Ok(())
}

pub(super) fn version(schematic: &mut Schematic, n: i32) -> Result<()> {
    schematic.data_version = n;
    schematic.version = schematic
        .data
        .version_for_data_version(n)?
        .unwrap_or_else(|| format!("data:{n}"));
    Ok(())
}

pub(super) fn dimensions(c: &Compound) -> Result<Position> {
    let mut p = [0; 3];
    for (i, key) in ["Width", "Height", "Length"].iter().enumerate() {
        let v = get(c, key)?;
        p[i] = if let V::Short(n) = v {
            *n as u16 as i32
        } else {
            number(v)?
        };
    }
    Ok(p)
}

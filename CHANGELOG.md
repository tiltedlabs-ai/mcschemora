# Changelog

## 0.2.0

- Compare regions and schematics with `==` in Python and Rust. Comparisons
  account for relative placement and ignore region names and file metadata.
  Python regions and schematics are now unhashable.
- Count blocks in whole regions using cached state totals. Partial selections
  skip empty cells and avoid cloning blocks.
- Reuse block states when loading Litematica and Java structure files. Read
  palette keys from each entry even when the declared data version differs.

## 0.1.0

Initial Python release for Minecraft schematic authoring, editing, conversion,
inspection, and rendering.

- Rust core with a typed Python interface and CPython 3.10+ ABI support.
- Java structure NBT/SNBT, Sponge schematic, Litematic, Bedrock structure, and
  wiki blueprint codecs. Available operations depend on edition and format.
- Region edits, selections, transforms, entity and inventory inspection,
  validation, and material-cost calculation.
- Textured PNG/GLB rendering, sprite diagrams, and wiki blueprint export.
- Pinned upstream catalogs, bundled conversion and recipe data, and explicit
  offline preparation through `MinecraftData.prepare()`.


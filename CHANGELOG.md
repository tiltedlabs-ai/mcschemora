# Changelog

## 0.3.1

- Renamed the CLI from `schemora` to `mcschemora`. Upgrade with
  `python -m pip install --upgrade mcschemora` and run `mcschemora --help`.
  Update scripts that use the old command. `python -m mcschemora` still works.
- Standalone archives now include the project name, version and platform,
  for example `mcschemora-0.3.1-linux-x86_64.tar.gz`.

## 0.3.0

- Install or upgrade with `python -m pip install --upgrade mcschemora` to get
  the new `schemora` command. Run `schemora --help` or `python -m mcschemora --help`.
- Convert, render, inspect, list materials, validate, and repair schematic files.
  Inspection, material counts, and validation support JSON output.
- Render PNG previews with custom camera angles and optional transparency,
  or export a GLB model.
- Standalone CLI downloads are available for Linux x86-64 and ARM64,
  macOS ARM64, and Windows x86-64. See the [command reference](https://tiltedlabs-ai.github.io/mcschemora/cli/).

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


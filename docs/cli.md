# Command line

After installation, run `mcschemora --help` or `mcschemora render --help` to see available options.
Try the commands below with the [workshop schematic](assets/examples/workshop.litematic).

## Inspect and count

```sh
mcschemora inspect workshop.litematic
mcschemora inspect workshop.litematic --json
mcschemora materials workshop.litematic
mcschemora materials workshop.litematic --ingredients --json > ingredients.json
```

Inspection summarizes the edition, version, non-air blocks, entities and
region dimensions. JSON includes the full [inspection report](sdk/inspection.md).
Materials lists construction items for Java schematics. Use `--ingredients` for
[raw material estimates](sdk/materials-and-costs.md). 

## Convert

```sh
mcschemora convert workshop.litematic workshop.schem
mcschemora convert workshop.schem older.schem --version 1.20.4
mcschemora convert workshop.litematic sponge-v2.schem --to schem2
```

The CLI infers formats from extensions. Use `--from` to specify an input
format and `--to` to set the conversion output format. Formats include
`litematic`, `schem`, `schem2`, `nbt`, `snbt`, `mcstructure` and `blueprint`
(`.wiki`). Wiki imports need an explicit Java version via `--input-version`.
For custom symbol palettes use the SDK. [Conversion support](sdk/conversion.md)
depends on the edition and version.

Use `--flatten` to combine regions for a single-region format. Exports that
would lose information fail unless you explicitly accept losses with
`--allow-loss`. Overlapping regions can still block export.

## Render

```sh
mcschemora render workshop.litematic workshop.png --size 2048 --transparent
mcschemora render workshop.litematic side.png --azimuth 90 --elevation 0
mcschemora render workshop.litematic workshop.glb
```

PNG defaults to a 1024 × 1024 isometric image on white. Use `--size` for
a square image from 1 through 4096 pixels. Azimuth starts at south and
increases toward east. Elevation ranges from −90° below to 90° overhead.
Camera, background and size options apply only to PNG.

## Validate and repair

```sh
mcschemora validate workshop.litematic --json
mcschemora repair workshop.litematic repaired.litematic
```

Validation reports errors, warnings and unknown checks. Repair applies the
[supported rules](sdk/validation.md), validates the result and writes a copy
in the same format. If errors remain, repair still writes the copy when it
can be exported safely and returns status 1.

## Files and automation

- Commands that write files require a separate output path. Use `--force` to replace an existing output.
- Catalogs and visual assets download on demand. Use `--cache-dir PATH` to choose a cache or `--offline` to use only [prepared data](sdk/minecraft-data.md).
- Reports go to standard output. Diagnostics go to standard error.
- Exit status 0 indicates success, 1 indicates an operation failure or validation errors, and 2 indicates a command-line parsing error.
